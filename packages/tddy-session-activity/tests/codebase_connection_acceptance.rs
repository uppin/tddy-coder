//! Acceptance: a split-repo session's codebase host stopping or starting to answer becomes that
//! session's `disconnected` (with the reason) / `connected` activity — once per settled transition,
//! never for a flap — so its own agent can pause repo work and an orchestrator watching the
//! session (`codebase_connection`) learns why. The watcher holds no loop: it reacts to the
//! discovery snapshots and call outcomes the daemon already has.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-codebase-connection-activity-events.md

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity::codebase_connection::{
    codebase_connection_activity, codebase_connection_text, unreachable_host_activity,
    CodebaseConnectionWatcher, CodebaseHostTransition, DisconnectReason, SubscriberLiveness,
};
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

const PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3a";
const SESSION_A: &str = "01a1fdd8-0000-7000-8000-0000000000c1";
const SESSION_B: &str = "01a1fdd8-0000-7000-8000-0000000000c2";
const STUDIO: &str = "mac-studio";
const LAPTOP: &str = "laptop";
const UDOO: &str = "udoo";
const DEBOUNCE: u64 = 10_000;
const NO_ANSWER: &str = "DEADLINE_EXCEEDED: peer in common room but RPC participant did not answer";

#[derive(Default)]
struct AHost {
    live: Mutex<HashSet<String>>,
}

impl SubscriberLiveness for AHost {
    fn is_live(&self, session_id: &str) -> bool {
        self.live.lock().unwrap().contains(session_id)
    }
}

struct World {
    host: Arc<AHost>,
    published: Arc<RecordingSessionNotificationSubscriber>,
    /// How many published notifications `forget_published` has put behind us.
    forgotten: Mutex<usize>,
    watcher: CodebaseConnectionWatcher,
}

fn a_world() -> World {
    let host = Arc::new(AHost::default());
    let published = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&published)));
    let watcher = CodebaseConnectionWatcher::new(
        bus,
        Arc::clone(&host) as Arc<dyn SubscriberLiveness>,
        DEBOUNCE,
    );
    World {
        host,
        published,
        forgotten: Mutex::new(0),
        watcher,
    }
}

fn a_split_session(session_id: &str, codebase_host: &str) -> CodebaseHostSubscription {
    CodebaseHostSubscription {
        session_id: session_id.to_string(),
        os_user: "dev".to_string(),
        project_id: PROJECT.to_string(),
        label: "tddy-coder".to_string(),
        codebase_host: codebase_host.to_string(),
    }
}

fn peers(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn line(session_id: &str, text: &str) -> (String, String) {
    (session_id.to_string(), text.to_string())
}

impl World {
    fn a_live_split_session(&self, session_id: &str, codebase_host: &str) {
        self.host
            .live
            .lock()
            .unwrap()
            .insert(session_id.to_string());
        self.watcher
            .subscribe(a_split_session(session_id, codebase_host));
    }

    /// A live session on `codebase_host`, already connected (its `connected` line cleared).
    fn a_connected_split_session(&self, session_id: &str, codebase_host: &str, at: u64) {
        self.a_live_split_session(session_id, codebase_host);
        self.watcher.on_peers(&peers(&[codebase_host]), at);
        self.forget_published();
    }

    fn forget_published(&self) {
        *self.forgotten.lock().unwrap() = self.published.received().len();
    }

    fn stops(&self, session_id: &str) {
        self.host.live.lock().unwrap().remove(session_id);
    }

    /// The codebase-connection activities published, as (session, text).
    fn connection_activities(&self) -> Vec<(String, String)> {
        let forgotten = *self.forgotten.lock().unwrap();
        self.published
            .received()
            .into_iter()
            .skip(forgotten)
            .filter(|n| n.source == SessionNotificationSource::CodebaseConnection)
            .map(|n| (n.session_id, n.text))
            .collect()
    }
}

// --- the line ---

#[test]
fn a_first_connection_reads_as_connected() {
    let text = codebase_connection_text(&CodebaseHostTransition::Connected {
        codebase_host: STUDIO.to_string(),
        away_ms: None,
    });

    assert_eq!(text, "codebase host mac-studio connected");
}

#[test]
fn a_reconnect_reads_as_one_line_naming_how_long_the_host_was_away() {
    let text = codebase_connection_text(&CodebaseHostTransition::Connected {
        codebase_host: STUDIO.to_string(),
        away_ms: Some(125_000),
    });

    assert_eq!(
        text,
        "codebase host mac-studio connected again after 2m 05s"
    );
}

#[test]
fn a_disconnect_names_the_host_and_the_reason() {
    let left = codebase_connection_text(&CodebaseHostTransition::Disconnected {
        codebase_host: STUDIO.to_string(),
        reason: DisconnectReason::LeftTheRoom,
    });
    let silent = codebase_connection_text(&CodebaseHostTransition::Disconnected {
        codebase_host: UDOO.to_string(),
        reason: DisconnectReason::DidNotAnswer(NO_ANSWER.to_string()),
    });

    assert_eq!(
        (left.as_str(), silent.as_str()),
        (
            "codebase host mac-studio disconnected: left the common room",
            "codebase host udoo disconnected: did not answer: DEADLINE_EXCEEDED: peer in common room but RPC participant did not answer",
        )
    );
}

#[test]
fn the_activity_is_the_split_sessions_record_its_agent_must_act_on() {
    let n = codebase_connection_activity(
        &a_split_session(SESSION_A, STUDIO),
        &CodebaseHostTransition::Disconnected {
            codebase_host: STUDIO.to_string(),
            reason: DisconnectReason::LeftTheRoom,
        },
        7,
    );

    assert_eq!(
        (
            n.session_id.as_str(),
            n.os_user.as_str(),
            n.label.as_str(),
            n.kind,
            n.source,
            n.at_unix_ms
        ),
        (
            SESSION_A,
            "dev",
            "tddy-coder",
            SessionNotificationKind::AttentionRequired,
            SessionNotificationSource::CodebaseConnection,
            7
        )
    );
}

#[test]
fn a_codebase_host_transition_is_not_hidden_from_the_sessions_watchers() {
    // Its subject is the split session itself, so it is not "a session's own" private record.
    assert!(!SessionNotificationSource::CodebaseConnection.is_a_sessions_own());
}

// --- the watcher: establishment and transitions ---

#[test]
fn subscribing_announces_nothing() {
    let world = a_world();

    world.a_live_split_session(SESSION_A, STUDIO);

    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn the_first_sight_of_the_host_is_announced_as_connected() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);

    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);

    assert_eq!(
        world.connection_activities(),
        vec![line(SESSION_A, "codebase host mac-studio connected")]
    );
}

#[test]
fn a_host_away_past_the_debounce_is_announced_disconnected_once() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.watcher.on_peers(&peers(&[]), 2_000);
    world.watcher.settle(2_000 + DEBOUNCE - 1);
    let before = world.connection_activities();
    world.watcher.settle(2_000 + DEBOUNCE);
    world.watcher.settle(2_000 + DEBOUNCE * 3);
    world.watcher.on_peers(&peers(&[]), 2_000 + DEBOUNCE * 4);

    assert_eq!(before, vec![], "nothing inside the debounce");
    assert_eq!(
        world.connection_activities(),
        vec![line(
            SESSION_A,
            "codebase host mac-studio disconnected: left the common room"
        )]
    );
}

#[test]
fn a_flap_inside_the_debounce_announces_nothing() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.watcher.on_peers(&peers(&[]), 2_000);
    world.watcher.on_peers(&peers(&[STUDIO]), 4_000);
    world.watcher.on_peers(&peers(&[]), 5_000);
    world.watcher.on_peers(&peers(&[STUDIO]), 6_000);
    world.watcher.settle(2_000 + DEBOUNCE * 2);

    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn a_host_back_after_a_disconnect_is_announced_with_how_long_it_was_away() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);
    world.watcher.on_peers(&peers(&[]), 2_000);
    world.watcher.settle(2_000 + DEBOUNCE);

    let transitions = world.watcher.on_peers(&peers(&[STUDIO]), 127_000);

    assert_eq!(
        transitions,
        vec![CodebaseHostTransition::Connected {
            codebase_host: STUDIO.to_string(),
            away_ms: Some(125_000),
        }]
    );
    assert_eq!(
        world.connection_activities().last().cloned(),
        Some(line(
            SESSION_A,
            "codebase host mac-studio connected again after 2m 05s"
        ))
    );
}

#[test]
fn a_host_in_the_room_that_does_not_answer_is_disconnected_with_the_failure() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, UDOO, 1_000);

    world.watcher.on_unanswered(UDOO, NO_ANSWER, 2_000);
    world.watcher.on_peers(&peers(&[UDOO]), 3_000); // still "present" in the room
    world.watcher.settle(2_000 + DEBOUNCE);

    assert_eq!(
        world.connection_activities(),
        vec![line(
            SESSION_A,
            "codebase host udoo disconnected: did not answer: DEADLINE_EXCEEDED: peer in common room but RPC participant did not answer"
        )]
    );
}

#[test]
fn an_answer_after_a_silent_host_is_announced_connected_again() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, UDOO, 1_000);
    world.watcher.on_unanswered(UDOO, NO_ANSWER, 2_000);
    world.watcher.settle(2_000 + DEBOUNCE);

    world.watcher.on_answered(UDOO, 62_000);

    assert_eq!(
        world.connection_activities().last().cloned(),
        Some(line(
            SESSION_A,
            "codebase host udoo connected again after 1m 00s"
        ))
    );
}

#[test]
fn a_steady_presence_announces_nothing() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.watcher.on_peers(&peers(&[STUDIO]), 2_000);
    world.watcher.on_answered(STUDIO, 3_000);
    world.watcher.settle(3_000 + DEBOUNCE * 5);

    assert_eq!(world.connection_activities(), vec![]);
}

// --- the watcher: who hears it ---

#[test]
fn every_session_on_a_host_hears_its_transition_but_it_is_one_transition() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.a_live_split_session(SESSION_B, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);
    world.forget_published();
    world.watcher.on_peers(&peers(&[]), 2_000);

    let transitions = world.watcher.settle(2_000 + DEBOUNCE);

    assert_eq!(transitions.len(), 1);
    let mut sessions: Vec<String> = world
        .connection_activities()
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    sessions.sort();
    assert_eq!(sessions, vec![SESSION_A.to_string(), SESSION_B.to_string()]);
}

#[test]
fn another_hosts_departure_is_not_this_sessions_news() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.watcher.on_peers(&peers(&[STUDIO, LAPTOP]), 2_000);
    world.watcher.on_peers(&peers(&[STUDIO]), 3_000);
    world.watcher.on_unanswered(LAPTOP, NO_ANSWER, 3_000);
    world.watcher.settle(3_000 + DEBOUNCE);

    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn a_stopped_session_hears_nothing_and_is_dropped() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.stops(SESSION_A);
    world.watcher.on_peers(&peers(&[]), 2_000);
    world.watcher.settle(2_000 + DEBOUNCE);

    assert_eq!(world.connection_activities(), vec![]);
    assert_eq!(world.watcher.watched_hosts(), Vec::<String>::new());
}

#[test]
fn an_unsubscribed_session_hears_no_more() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.watcher.unsubscribe(SESSION_A);
    world.watcher.on_peers(&peers(&[]), 2_000);
    world.watcher.settle(2_000 + DEBOUNCE);

    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn resubscribing_onto_another_host_watches_the_new_host() {
    let world = a_world();
    world.a_connected_split_session(SESSION_A, STUDIO, 1_000);

    world.watcher.subscribe(a_split_session(SESSION_A, LAPTOP));
    world.watcher.on_peers(&peers(&[LAPTOP]), 2_000);
    world.watcher.on_peers(&peers(&[]), 3_000);
    world.watcher.settle(3_000 + DEBOUNCE);

    assert_eq!(
        world.connection_activities(),
        vec![
            line(SESSION_A, "codebase host laptop connected"),
            line(
                SESSION_A,
                "codebase host laptop disconnected: left the common room"
            ),
        ]
    );
}

#[test]
fn the_watched_hosts_are_those_a_live_session_names() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.a_live_split_session(SESSION_B, LAPTOP);
    world.a_live_split_session("01a1fdd8-0000-7000-8000-0000000000c3", STUDIO);

    assert_eq!(
        world.watcher.watched_hosts(),
        vec![LAPTOP.to_string(), STUDIO.to_string()]
    );
}

// --- a cross-host watch over an unreachable host ---

#[test]
fn an_unreachable_followed_host_reads_as_a_disconnect_of_the_watched_session() {
    let n = unreachable_host_activity(SESSION_A, "dev", "tddy-coder", UDOO, NO_ANSWER, 9);

    assert_eq!(
        (
            n.session_id.as_str(),
            n.kind,
            n.source,
            n.text.as_str(),
            n.at_unix_ms
        ),
        (
            SESSION_A,
            SessionNotificationKind::AttentionRequired,
            SessionNotificationSource::CodebaseConnection,
            "codebase host udoo disconnected: did not answer: DEADLINE_EXCEEDED: peer in common room but RPC participant did not answer",
            9
        )
    );
}
