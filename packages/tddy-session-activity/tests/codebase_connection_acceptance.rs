//! Acceptance: a split-repo session's codebase host leaving or rejoining the common room becomes
//! that session's `disconnected` / `connected` activity, so an orchestrator watching the session
//! (`codebase_connection`) learns why its agent's file and git calls fail. The watcher holds no
//! loop: it reacts to the discovery snapshots the daemon already takes (work item n27).
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-codebase-connection-activity-events.md

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use tddy_daemon_kernel::session_notification::{
    SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity::codebase_connection::{
    codebase_connection_activity, codebase_connection_text, CodebaseConnectionWatcher,
    CodebaseHostPresence, CodebaseHostSubscription, CodebaseHostTransition, SubscriberLiveness,
};
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};

const PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3a";
const SESSION_A: &str = "01a1fdd8-0000-7000-8000-0000000000c1";
const SESSION_B: &str = "01a1fdd8-0000-7000-8000-0000000000c2";
const STUDIO: &str = "mac-studio";
const LAPTOP: &str = "laptop";
const AGENT_HOST: &str = "agent-host";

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
    watcher: CodebaseConnectionWatcher,
}

fn a_world() -> World {
    let host = Arc::new(AHost::default());
    let published = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&published)));
    let watcher =
        CodebaseConnectionWatcher::new(bus, Arc::clone(&host) as Arc<dyn SubscriberLiveness>);
    World {
        host,
        published,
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

    fn stops(&self, session_id: &str) {
        self.host.live.lock().unwrap().remove(session_id);
    }

    /// The codebase-connection activities published, as (session, text).
    fn connection_activities(&self) -> Vec<(String, String)> {
        self.published
            .received()
            .into_iter()
            .filter(|n| n.source == SessionNotificationSource::CodebaseConnection)
            .map(|n| (n.session_id, n.text))
            .collect()
    }
}

// --- the line ---

#[test]
fn a_disconnect_reads_as_one_line_naming_the_host() {
    let text = codebase_connection_text(&CodebaseHostTransition {
        codebase_host: STUDIO.to_string(),
        to: CodebaseHostPresence::Disconnected,
        away_ms: None,
    });

    assert_eq!(text, "codebase host mac-studio disconnected");
}

#[test]
fn a_reconnect_reads_as_one_line_naming_how_long_the_host_was_away() {
    let text = codebase_connection_text(&CodebaseHostTransition {
        codebase_host: STUDIO.to_string(),
        to: CodebaseHostPresence::Connected,
        away_ms: Some(125_000),
    });

    assert_eq!(
        text,
        "codebase host mac-studio connected again after 2m 05s"
    );
}

#[test]
fn the_activity_is_the_split_sessions_own_record_under_its_label() {
    let n = codebase_connection_activity(
        &a_split_session(SESSION_A, STUDIO),
        &CodebaseHostTransition {
            codebase_host: STUDIO.to_string(),
            to: CodebaseHostPresence::Disconnected,
            away_ms: None,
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
            SessionNotificationKind::Activity,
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

// --- the watcher ---

#[test]
fn the_first_snapshot_is_a_baseline_and_announces_nothing() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);

    let transitions = world.watcher.on_peers(&peers(&[STUDIO, AGENT_HOST]), 1_000);

    assert_eq!(transitions, vec![]);
    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn a_host_leaving_the_room_is_announced_on_its_session() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);

    world.watcher.on_peers(&peers(&[]), 2_000);

    assert_eq!(
        world.connection_activities(),
        vec![(
            SESSION_A.to_string(),
            "codebase host mac-studio disconnected".to_string()
        )]
    );
}

#[test]
fn a_host_rejoining_is_announced_with_how_long_it_was_away() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);
    world.watcher.on_peers(&peers(&[]), 2_000);

    let transitions = world.watcher.on_peers(&peers(&[STUDIO]), 127_000);

    assert_eq!(
        transitions,
        vec![CodebaseHostTransition {
            codebase_host: STUDIO.to_string(),
            to: CodebaseHostPresence::Connected,
            away_ms: Some(125_000),
        }]
    );
    assert_eq!(
        world.connection_activities().last().cloned(),
        Some((
            SESSION_A.to_string(),
            "codebase host mac-studio connected again after 2m 05s".to_string()
        ))
    );
}

#[test]
fn a_steady_presence_announces_nothing() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);
    world.watcher.on_peers(&peers(&[]), 2_000);

    world.watcher.on_peers(&peers(&[]), 3_000);
    world.watcher.on_peers(&peers(&[AGENT_HOST]), 4_000);

    assert_eq!(
        world.connection_activities().len(),
        1,
        "only the one disconnect"
    );
}

#[test]
fn a_host_absent_at_the_baseline_is_announced_when_it_first_appears() {
    // A session resumed while its codebase host was away: its first sight is news.
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[]), 1_000);

    world.watcher.on_peers(&peers(&[STUDIO]), 5_000);

    assert_eq!(
        world.connection_activities(),
        vec![(
            SESSION_A.to_string(),
            "codebase host mac-studio connected again after 0m 04s".to_string()
        )]
    );
}

#[test]
fn every_session_on_a_host_hears_its_transition_but_it_is_one_transition() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.a_live_split_session(SESSION_B, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);

    let transitions = world.watcher.on_peers(&peers(&[]), 2_000);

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
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO, LAPTOP]), 1_000);

    world.watcher.on_peers(&peers(&[STUDIO]), 2_000);

    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn a_stopped_session_hears_nothing_and_is_dropped() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);

    world.stops(SESSION_A);
    world.watcher.on_peers(&peers(&[]), 2_000);

    assert_eq!(world.connection_activities(), vec![]);
    assert_eq!(world.watcher.watched_hosts(), Vec::<String>::new());
}

#[test]
fn an_unsubscribed_session_hears_no_more() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO]), 1_000);

    world.watcher.unsubscribe(SESSION_A);
    world.watcher.on_peers(&peers(&[]), 2_000);

    assert_eq!(world.connection_activities(), vec![]);
}

#[test]
fn resubscribing_onto_another_host_watches_the_new_host() {
    let world = a_world();
    world.a_live_split_session(SESSION_A, STUDIO);
    world.watcher.on_peers(&peers(&[STUDIO, LAPTOP]), 1_000);

    world.watcher.subscribe(a_split_session(SESSION_A, LAPTOP));
    world.watcher.on_peers(&peers(&[LAPTOP]), 2_000);
    world.watcher.on_peers(&peers(&[]), 3_000);

    assert_eq!(
        world.connection_activities(),
        vec![(
            SESSION_A.to_string(),
            "codebase host laptop disconnected".to_string()
        )]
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
