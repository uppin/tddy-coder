//! Pending waits: an orchestrator's open `WaitSessionWatchEvents` streams are listed, never
//! silently taken over, and stopped with a cause the held call answers.
//!
//! The store is the real one over a temporary data directory. Time is passed in.
//!
//! Feature: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md

use pretty_assertions::assert_eq;
use tddy_session_activity::api::session_waits::{
    ReplacedWait, WaitScope, WaitStopCause, WaitStopRefusal,
};
use tddy_session_activity::api::session_watches::{WatchKind, WatchOwner};
use tddy_session_activity::session_watches::SessionWatchStore;

const PROJECT: &str = "project-a";
const ADA: &str = "ada";
const ORCHESTRATOR: &str = "01900000-0000-7000-8000-AABB00000800";
const OTHER_ORCHESTRATOR: &str = "01900000-0000-7000-8000-AABB00000801";
const NOW: u64 = 1_790_000_000_000;
const A_MINUTE_MS: u64 = 60_000;

struct AHost {
    _data_dir: tempfile::TempDir,
    store: SessionWatchStore,
}

impl AHost {
    fn new() -> Self {
        let data_dir = tempfile::tempdir().unwrap();
        let store = SessionWatchStore::open_on(tddy_fs_testing::disk_fs(), data_dir.path())
            .expect("the store opens");
        Self {
            _data_dir: data_dir,
            store,
        }
    }

    /// `owner` waits as `wait_id` on `watch_ids` for a minute from `now`.
    fn waits(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        watch_ids: &[&str],
        now: u64,
    ) -> Vec<String> {
        self.store
            .register_wait(owner, wait_id, scope_of(watch_ids), now + A_MINUTE_MS, now)
            .other_wait_ids
    }

    fn wait_ids_of(&self, owner: &WatchOwner, now: u64) -> Vec<String> {
        self.store
            .pending_waits_of(owner, now)
            .into_iter()
            .map(|wait| wait.wait_id)
            .collect()
    }
}

fn orchestrator(session_id: &str) -> WatchOwner {
    WatchOwner {
        project_id: PROJECT.to_string(),
        session_id: session_id.to_string(),
        os_user: ADA.to_string(),
    }
}

fn scope_of(watch_ids: &[&str]) -> WaitScope {
    WaitScope {
        watch_ids: watch_ids.iter().map(|id| id.to_string()).collect(),
        ..WaitScope::default()
    }
}

// ── listing ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_wait_is_listed_with_what_it_covers_its_start_and_its_deadline() {
    // Given an orchestrator waiting on two watches for one child's questions
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    let scope = WaitScope {
        watch_ids: vec!["w-1".to_string(), "w-2".to_string()],
        session_ids: vec!["child-1".to_string()],
        kinds: vec![WatchKind::Question],
    };
    host.store
        .register_wait(&me, "s-1", scope.clone(), NOW + A_MINUTE_MS, NOW);

    // When it lists its waits
    let waits = host.store.pending_waits_of(&me, NOW + 1);

    // Then the one wait is listed with its scope, start and deadline
    assert_eq!(
        waits
            .iter()
            .map(|w| (
                w.wait_id.clone(),
                w.scope.clone(),
                w.started_at_unix_ms,
                w.deadline_unix_ms
            ))
            .collect::<Vec<_>>(),
        vec![("s-1".to_string(), scope, NOW, NOW + A_MINUTE_MS)]
    );
}

#[test]
fn a_waits_next_call_keeps_its_start_and_moves_its_deadline() {
    // Given a wait whose stream calls again thirty seconds later
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    host.waits(&me, "s-1", &["w-1"], NOW);
    host.waits(&me, "s-1", &["w-1"], NOW + 30_000);

    // When it is listed
    let waits = host.store.pending_waits_of(&me, NOW + 30_001);

    // Then it is still one wait, started at its first call, due a minute after its latest
    assert_eq!(
        waits
            .iter()
            .map(|w| (w.started_at_unix_ms, w.deadline_unix_ms))
            .collect::<Vec<_>>(),
        vec![(NOW, NOW + 30_000 + A_MINUTE_MS)]
    );
}

#[test]
fn the_operator_sees_every_orchestrators_waits_in_the_project() {
    // Given two orchestrators of the project each waiting
    let host = AHost::new();
    host.waits(&orchestrator(ORCHESTRATOR), "s-1", &["w-1"], NOW);
    host.waits(&orchestrator(OTHER_ORCHESTRATOR), "s-2", &["w-2"], NOW + 1);

    // When the operator lists the project's waits
    let waits = host.store.pending_waits_in_project(PROJECT, NOW + 2);

    // Then both are listed, oldest first, each with its owner
    assert_eq!(
        waits
            .iter()
            .map(|w| (w.wait_id.clone(), w.owner.session_id.clone()))
            .collect::<Vec<_>>(),
        vec![
            ("s-1".to_string(), ORCHESTRATOR.to_string()),
            ("s-2".to_string(), OTHER_ORCHESTRATOR.to_string()),
        ]
    );
}

#[test]
fn registering_a_wait_answers_the_ids_of_the_owners_other_waits() {
    // Given an orchestrator already waiting on one watch, and another orchestrator waiting too
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    host.waits(&me, "s-1", &["w-1"], NOW);
    host.waits(&orchestrator(OTHER_ORCHESTRATOR), "s-9", &["w-9"], NOW);

    // When it starts a second wait on a different watch
    let others = host.waits(&me, "s-2", &["w-2"], NOW + 1);

    // Then the answer names its own other wait, and nobody else's
    assert_eq!(others, vec!["s-1".to_string()]);
}

// ── takeover ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_wait_over_a_held_watch_replaces_the_old_wait_and_says_so() {
    // Given a wait holding two watches
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    host.waits(&me, "s-1", &["w-1", "w-2"], NOW);

    // When a new wait of the same orchestrator names one of them
    let registration = host.store.register_wait(
        &me,
        "s-2",
        scope_of(&["w-2", "w-3"]),
        NOW + 1 + A_MINUTE_MS,
        NOW + 1,
    );

    // Then the answer names the replaced wait and the watch it took, the old wait has ended as
    // replaced, and only the new one is pending
    assert_eq!(
        (
            registration.replaced,
            host.store.wait_stop_cause("s-1", NOW + 2),
            host.wait_ids_of(&me, NOW + 2),
        ),
        (
            vec![ReplacedWait {
                wait_id: "s-1".to_string(),
                watch_ids: vec!["w-2".to_string()],
            }],
            Some(WaitStopCause::Replaced {
                by_wait_id: "s-2".to_string()
            }),
            vec!["s-2".to_string()],
        )
    );
}

// ── stopping ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_operators_cancel_ends_the_wait_as_cancelled_by_the_user() {
    // Given an orchestrator with two waits, one of them watched by its held call
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    host.waits(&me, "s-1", &["w-1"], NOW);
    host.waits(&me, "s-2", &["w-2"], NOW);
    let held_call = host.store.watch_wait_stop("s-1");

    // When the operator cancels it from the web
    let stopped = host
        .store
        .cancel_wait(PROJECT, "s-1", ADA, NOW + 1)
        .expect("the wait is cancelled");

    // Then the held call learns it was the user, and the answer names the waits left
    let user = WaitStopCause::CancelledByUser {
        os_user: ADA.to_string(),
    };
    assert_eq!(
        (
            stopped.cause.clone(),
            held_call.borrow().clone(),
            stopped.other_wait_ids
        ),
        (user.clone(), Some(user), vec!["s-2".to_string()])
    );
}

#[test]
fn the_agents_stop_ends_the_wait_as_stopped_by_the_agent() {
    // Given an orchestrator's wait
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    host.waits(&me, "s-1", &["w-1"], NOW);

    // When the agent stops it
    let stopped = host
        .store
        .stop_own_wait(&me, "s-1", NOW + 1)
        .expect("the wait is stopped");

    // Then it ended stopped by the agent and nothing is pending
    assert_eq!(
        (stopped.cause, host.wait_ids_of(&me, NOW + 2)),
        (WaitStopCause::StoppedByAgent, Vec::<String>::new())
    );
}

#[test]
fn a_wait_past_its_deadline_is_no_longer_listed_and_ended_timed_out() {
    // Given a wait due a minute from now
    let host = AHost::new();
    let me = orchestrator(ORCHESTRATOR);
    host.waits(&me, "s-1", &["w-1"], NOW);

    // When its deadline passes with no further call
    let later = NOW + A_MINUTE_MS + 1;

    // Then it is not listed and its cause is a timeout
    assert_eq!(
        (
            host.wait_ids_of(&me, later),
            host.store.wait_stop_cause("s-1", later)
        ),
        (Vec::<String>::new(), Some(WaitStopCause::TimedOut))
    );
}

#[test]
fn an_orchestrator_cannot_stop_another_orchestrators_wait() {
    // Given another orchestrator's wait
    let host = AHost::new();
    host.waits(&orchestrator(OTHER_ORCHESTRATOR), "s-9", &["w-9"], NOW);

    // When this orchestrator tries to stop it
    let refused = host
        .store
        .stop_own_wait(&orchestrator(ORCHESTRATOR), "s-9", NOW + 1);

    // Then it is refused and the wait is still pending
    assert_eq!(
        (
            refused,
            host.wait_ids_of(&orchestrator(OTHER_ORCHESTRATOR), NOW + 2)
        ),
        (
            Err(WaitStopRefusal::NoSuchWait {
                wait_id: "s-9".to_string()
            }),
            vec!["s-9".to_string()],
        )
    );
}
