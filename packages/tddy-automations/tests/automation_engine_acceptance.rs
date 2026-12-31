//! Acceptance: the engine runs what is due — now for an idle target, once the target becomes idle
//! for a busy one, never for a stopped one — and records what each run did (`#automations` 2/4).
//!
//! The store is real, over a temporary data directory; the daemon's ports are a recording double
//! whose sessions' states the test sets. Time is the test's: every call names its `now`.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use support::{
    a_message, a_turn, ada_in_project_a, an_automation, the_store_over, RecordingPorts, CHILD,
    MAIN, MINUTE_MS, NOW, ORCHESTRATOR,
};
use tddy_automations::api::ports::{SessionEvent, TargetState};
use tddy_automations::{
    AutomationEngine, AutomationPatch, PendingRun, RunOutcome, RunRecord, SkipReason,
};

/// Half an hour after [`NOW`]: when a half-hourly automation created at `NOW` is first due.
const FIRST_DUE: u64 = NOW + 30 * MINUTE_MS;
/// When it is due a second time.
const SECOND_DUE: u64 = NOW + 60 * MINUTE_MS;

fn an_engine(
    store: &Arc<tddy_automations::AutomationStore>,
    ports: &Arc<RecordingPorts>,
) -> AutomationEngine {
    AutomationEngine::new(Arc::clone(store), Arc::clone(ports) as _)
}

fn became_idle(session_id: &str) -> SessionEvent {
    SessionEvent {
        scope: ada_in_project_a(),
        session_id: session_id.to_string(),
        kind: "became_idle".to_string(),
    }
}

#[tokio::test]
async fn a_due_send_turn_to_an_idle_target_is_delivered_once() {
    // Given main, idle, with a half-hourly turn for itself
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Idle));
    let automation = an_automation()
        .every(1_800)
        .sending_a_turn_to(MAIN, "review open PRs")
        .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);

    // When the engine ticks at the due time, and again a second later
    engine.tick(FIRST_DUE).await;
    engine.tick(FIRST_DUE + 1_000).await;

    // Then one turn, recorded, and the next run half an hour on
    assert_eq!(ports.delivered(), vec![a_turn(MAIN, "review open PRs")]);
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(
        after.state.last_run,
        Some(RunRecord {
            at_unix_ms: FIRST_DUE,
            outcome: RunOutcome::Delivered,
        })
    );
    assert_eq!(after.state.next_run_at_unix_ms, Some(SECOND_DUE));
}

#[tokio::test]
async fn nothing_runs_before_it_is_due() {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Idle));
    an_automation()
        .every(1_800)
        .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);

    // When
    engine.tick(FIRST_DUE - 1).await;

    // Then
    assert_eq!(ports.delivered(), vec![]);
}

#[tokio::test]
async fn a_due_send_turn_to_a_busy_target_waits_for_its_became_idle() {
    // Given main mid-turn when its automation comes due
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Busy));
    let automation = an_automation()
        .sending_a_turn_to(MAIN, "review open PRs")
        .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);
    engine.tick(FIRST_DUE).await;
    let pending = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(
        ports.delivered(),
        vec![],
        "nothing is typed into a turn in flight"
    );
    assert_eq!(
        pending.state.pending,
        Some(PendingRun {
            since_unix_ms: FIRST_DUE
        })
    );

    // When main's turn ends
    ports.set(MAIN, TargetState::Idle);
    engine
        .on_session_event(&became_idle(MAIN), FIRST_DUE + 5 * MINUTE_MS)
        .await;

    // Then the turn is delivered, once, and nothing is pending
    assert_eq!(ports.delivered(), vec![a_turn(MAIN, "review open PRs")]);
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(after.state.pending, None);
    assert_eq!(
        after.state.last_run,
        Some(RunRecord {
            at_unix_ms: FIRST_DUE + 5 * MINUTE_MS,
            outcome: RunOutcome::Delivered,
        })
    );
}

#[tokio::test]
async fn another_sessions_became_idle_does_not_release_the_run() {
    // Given main's pending run
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(
        RecordingPorts::default()
            .with_session(MAIN, TargetState::Busy)
            .with_session(CHILD, TargetState::Idle),
    );
    an_automation()
        .sending_a_turn_to(MAIN, "review open PRs")
        .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);
    engine.tick(FIRST_DUE).await;

    // When a child becomes idle
    engine
        .on_session_event(&became_idle(CHILD), FIRST_DUE + MINUTE_MS)
        .await;

    // Then
    assert_eq!(ports.delivered(), vec![]);
}

#[tokio::test]
async fn a_second_due_run_while_one_is_pending_is_coalesced() {
    // Given main busy through two due times
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Busy));
    let automation = an_automation()
        .every(1_800)
        .sending_a_turn_to(MAIN, "review open PRs")
        .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);
    engine.tick(FIRST_DUE).await;

    // When the second run comes due, then main becomes idle
    engine.tick(SECOND_DUE).await;
    let coalesced = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    ports.set(MAIN, TargetState::Idle);
    engine
        .on_session_event(&became_idle(MAIN), SECOND_DUE + MINUTE_MS)
        .await;

    // Then the second run was coalesced into the first, and one turn is delivered
    assert_eq!(
        coalesced.state.last_run,
        Some(RunRecord {
            at_unix_ms: SECOND_DUE,
            outcome: RunOutcome::Coalesced,
        })
    );
    assert_eq!(
        coalesced.state.pending,
        Some(PendingRun {
            since_unix_ms: FIRST_DUE
        })
    );
    assert_eq!(ports.delivered(), vec![a_turn(MAIN, "review open PRs")]);
}

#[tokio::test]
async fn a_due_run_for_a_stopped_target_is_skipped() {
    // Given a stopped main
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Stopped));
    let automation = an_automation().created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);

    // When
    engine.tick(FIRST_DUE).await;

    // Then nothing is delivered or held, and the next run is scheduled
    assert_eq!(ports.delivered(), vec![]);
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(
        after.state.last_run,
        Some(RunRecord {
            at_unix_ms: FIRST_DUE,
            outcome: RunOutcome::Skipped {
                reason: SkipReason::TargetStopped
            },
        })
    );
    assert_eq!(after.state.pending, None);
    assert_eq!(after.state.next_run_at_unix_ms, Some(SECOND_DUE));
}

#[tokio::test]
async fn a_refused_delivery_is_recorded_as_failed_with_the_refusal() {
    // Given an idle main whose agent takes no turns
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(
        RecordingPorts::default()
            .with_session(MAIN, TargetState::Idle)
            .refusing(MAIN, "agent codex-acp declares no turn_input"),
    );
    let automation = an_automation().created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);

    // When
    engine.tick(FIRST_DUE).await;

    // Then
    let after = store
        .get(&ada_in_project_a(), &automation.automation_id)
        .unwrap();
    assert_eq!(
        after.state.last_run,
        Some(RunRecord {
            at_unix_ms: FIRST_DUE,
            outcome: RunOutcome::Failed {
                error: "agent codex-acp declares no turn_input".to_string()
            },
        })
    );
}

#[tokio::test]
async fn a_due_post_message_is_posted_from_the_creator_session() {
    // Given an orchestrator's automation posting to main's inbox
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Idle));
    an_automation()
        .created_by(ORCHESTRATOR)
        .posting_a_message_to(MAIN, "stack status: 3 of 4 green")
        .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);

    // When
    engine.tick(FIRST_DUE).await;

    // Then
    assert_eq!(
        ports.delivered(),
        vec![a_message(ORCHESTRATOR, MAIN, "stack status: 3 of 4 green")]
    );
}

#[tokio::test]
async fn a_disabled_automation_never_runs_and_drops_its_pending_run() {
    // Given main's pending run
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Busy));
    let automation = an_automation().created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);
    engine.tick(FIRST_DUE).await;

    // When it is disabled, then main becomes idle and time passes
    let disabled = store
        .update(
            &ada_in_project_a(),
            &automation.automation_id,
            AutomationPatch {
                enabled: Some(false),
                ..AutomationPatch::default()
            },
            FIRST_DUE + MINUTE_MS,
        )
        .unwrap();
    ports.set(MAIN, TargetState::Idle);
    engine
        .on_session_event(&became_idle(MAIN), FIRST_DUE + 2 * MINUTE_MS)
        .await;
    engine.tick(SECOND_DUE).await;

    // Then
    assert_eq!(disabled.state.pending, None);
    assert_eq!(ports.delivered(), vec![]);
}

#[tokio::test]
async fn a_pending_run_survives_reopening_the_store() {
    // Given main's pending run, and a daemon restart
    let data_dir = tempfile::tempdir().unwrap();
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Busy));
    {
        let store = the_store_over(data_dir.path(), NOW);
        an_automation()
            .sending_a_turn_to(MAIN, "review open PRs")
            .created_in(&store, &ada_in_project_a(), NOW);
        an_engine(&store, &ports).tick(FIRST_DUE).await;
    }
    let reopened = the_store_over(data_dir.path(), FIRST_DUE + MINUTE_MS);
    let engine = an_engine(&reopened, &ports);

    // When main becomes idle after the restart
    ports.set(MAIN, TargetState::Idle);
    engine
        .on_session_event(&became_idle(MAIN), FIRST_DUE + 2 * MINUTE_MS)
        .await;

    // Then the held turn is delivered
    assert_eq!(ports.delivered(), vec![a_turn(MAIN, "review open PRs")]);
}

#[tokio::test]
async fn a_cron_automation_runs_at_its_match() {
    // Given an every-five-minutes cron
    let data_dir = tempfile::tempdir().unwrap();
    let store = the_store_over(data_dir.path(), NOW);
    let ports = Arc::new(RecordingPorts::default().with_session(MAIN, TargetState::Idle));
    let automation =
        an_automation()
            .on_cron("*/5 * * * *")
            .created_in(&store, &ada_in_project_a(), NOW);
    let engine = an_engine(&store, &ports);
    let due = automation
        .state
        .next_run_at_unix_ms
        .expect("a cron automation has a next run");

    // When
    engine.tick(due).await;

    // Then
    assert_eq!(ports.delivered(), vec![a_turn(MAIN, "review open PRs")]);
    assert!(
        due > NOW && due <= NOW + 5 * MINUTE_MS,
        "the next five-minute mark"
    );
}
