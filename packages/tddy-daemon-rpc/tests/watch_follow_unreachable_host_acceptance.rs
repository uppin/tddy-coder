//! Acceptance: a cross-host watch keeps working when one of the hosts it must follow cannot be
//! followed — the unreachable host is recorded as `codebase_connection` activity of the watched
//! session (its own agent and watchers both hear it) instead of failing the create or the renew,
//! the other hosts' follow still runs, and a follow that succeeds where the log holds the refusal
//! is announced as the host answering again.
//!
//! Three hosts: the orchestrator on `host-a` (relaying), a session on `host-b` whose daemon keeps
//! no notification relay (it answers the listing, refuses the follow), and one on `host-c` that
//! relays. Everything each host answers is the real exec tool the session's tddy-tools calls.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-codebase-connection-activity-events.md — the follow's
//! partial success (`follow_elsewhere`).

mod support;

use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_relaying, a_host_signing_without_relay, a_workspace_in, Host, InProcessPeers, HOST_A,
    HOST_B, THIS_PROJECT,
};
use tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings;
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity::project_notification_log::ProjectNotificationLog;
use tddy_session_activity::session_notifications::{
    SessionNotification, SessionNotificationBus, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_lifecycle::test_util::{test_config, TEST_TOKEN, TEST_USER};

const CREATE_SESSION_WATCH: &str = "CreateSessionWatch";
const RENEW_SESSION_WATCH: &str = "RenewSessionWatch";
const LIST_PROJECT_SESSIONS: &str = "ListProjectSessions";
const HOST_C: &str = "host-c";

const TIMINGS: WakeTimings = WakeTimings {
    settle: Duration::from_millis(50),
    min_gap: Duration::from_millis(200),
};
/// How soon a relay retries a host that did not take its batch.
const RELAY_RETRY: Duration = Duration::from_millis(50);
/// How long anything relayed is given to arrive.
const ARRIVAL_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a started session is given to become visible to the cross-host listing.
const VISIBILITY_TIMEOUT: Duration = Duration::from_secs(15);

struct World {
    a: Host,
    b: Host,
    c_bus: Arc<SessionNotificationBus>,
    orchestrator: String,
    on_b: String,
    on_c: String,
    os_user: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _a_bus) = a_host_relaying(HOST_A, &peers, TIMINGS, RELAY_RETRY);
    // host-b answers its listing and verifies the fleet's tokens but keeps no relay: a follow
    // there is refused.
    let (b, _b_bus) = a_host_signing_without_relay(HOST_B, &peers, TIMINGS);
    let (c, c_bus) = a_host_relaying(HOST_C, &peers, TIMINGS, RELAY_RETRY);
    let orchestrator = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&orchestrator);
    let on_b = a_workspace_in(&b.daemon, THIS_PROJECT).await;
    let on_c = a_workspace_in(&c.daemon, THIS_PROJECT).await;
    let os_user = test_config()
        .os_user_for_github(TEST_USER)
        .expect("the test user maps to an OS user");
    World {
        a,
        b,
        c_bus,
        orchestrator,
        on_b,
        on_c,
        os_user,
    }
}

async fn call_on(host: &Host, caller: &str, tool: &str, args: Value) -> ExecuteToolResponse {
    host.daemon
        .execute_tool(Request::direct(ExecuteToolRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: caller.to_string(),
            tool_name: tool.to_string(),
            args_json: args.to_string(),
            daemon_instance_id: String::new(),
            conversation_id: String::new(),
        }))
        .await
        .expect("the exec-tool call is served")
        .into_inner()
}

fn accepted(answer: ExecuteToolResponse, what: &str) -> Value {
    assert!(
        !answer.is_error,
        "{what} was refused: {}",
        answer.error_message
    );
    serde_json::from_str(&answer.result_json).expect("the answer is JSON")
}

impl World {
    /// A fresh handle on `a`'s project log, reading what the relay and the follow records wrote.
    fn a_log(&self) -> ProjectNotificationLog {
        let sessions = self.a.sessions.path().join("sessions");
        ProjectNotificationLog::open(
            &self.a.sessions.path().join("notification-log"),
            Arc::new(move |_os_user: &str| Some(sessions.clone())),
        )
        .expect("the project log opens")
    }

    /// The codebase-connection records of `session` for `host`, in `a`'s project log, oldest last.
    fn codebase_records_for(&self, session: &str, host: &str) -> Vec<String> {
        self.a_log()
            .records_after(THIS_PROJECT, &self.os_user, 0)
            .0
            .into_iter()
            .filter(|record| {
                record.session_id == session
                    && record.source == SessionNotificationSource::CodebaseConnection
                    && record.daemon_instance_id.as_deref() == Some(host)
            })
            .map(|record| record.text)
            .collect()
    }
}

/// `a_workspace_in` answers the session id before the session's record is visible to every
/// surface that lists it: a watch created in the same instant can be refused "cannot be seen on
/// any connected host" before the started session's own host lists it. The world is ready when
/// both sessions are listed — this waits, bounded, for exactly that.
async fn both_sessions_are_listed(world: &World) {
    tokio::time::timeout(VISIBILITY_TIMEOUT, async {
        loop {
            let listed = accepted(
                call_on(
                    &world.a,
                    &world.orchestrator,
                    LIST_PROJECT_SESSIONS,
                    json!({}),
                )
                .await,
                LIST_PROJECT_SESSIONS,
            );
            let holds = |session: &str, host: &str| {
                listed["sessions"]
                    .as_array()
                    .map(|sessions| {
                        sessions.iter().any(|row| {
                            row["session_id"] == json!(session)
                                && row["daemon_instance_id"] == json!(host)
                        })
                    })
                    .unwrap_or(false)
            };
            if holds(&world.on_b, HOST_B) && holds(&world.on_c, HOST_C) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("both watched sessions become visible to the listing");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_host_that_cannot_follow_is_recorded_rather_than_failing_the_watch() {
    // Given the orchestrator on host-a, and sessions to watch on host-b (no relay) and host-c
    let world = a_world().await;
    both_sessions_are_listed(&world).await;

    // When the orchestrator watches both
    let created = accepted(
        call_on(
            &world.a,
            &world.orchestrator,
            CREATE_SESSION_WATCH,
            json!({
                "session_ids": [&world.on_b, &world.on_c],
                "kinds": ["turn_finished"],
                "ttl_seconds": 3_600,
            }),
        )
        .await,
        CREATE_SESSION_WATCH,
    );
    let watch_id = created["watch_id"]
        .as_str()
        .expect("a watch id")
        .to_string();

    // Then the watch exists — the host that cannot follow did not fail it — and the log holds the
    // unreachable host as the watched session's own codebase_connection record
    let records = world.codebase_records_for(&world.on_b, HOST_B);
    assert_eq!(records.len(), 1, "one refusal record: {records:?}");
    assert!(
        records[0].starts_with(&format!(
            "codebase host {HOST_B} disconnected: did not answer: "
        )),
        "the refusal names the host and why: {:?}",
        records[0]
    );

    // And the session on host-c is still followed: its activity is relayed here
    world
        .c_bus
        .publish(SessionNotification {
            session_id: world.on_c.clone(),
            os_user: world.os_user.clone(),
            label: "on-c".to_string(),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::ActivityStatus,
            text: "Session on-c: Done".to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: Some("Done".to_string()),
            message: None,
            activity: None,
            at_unix_ms: 1_790_000_000_000,
        })
        .await;
    tokio::time::timeout(ARRIVAL_TIMEOUT, async {
        loop {
            let arrived = !world.codebase_records_for(&world.on_b, HOST_B).is_empty()
                && world
                    .a_log()
                    .records_after(THIS_PROJECT, &world.os_user, 0)
                    .0
                    .iter()
                    .any(|record| record.session_id == world.on_c);
            if arrived {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the followed session on host-c is relayed to host-a's log");

    // When host-b gains a relay and the watch is renewed
    world.b.daemon.handlers().start_notification_relay(
        world.b.sessions.path().join("notification-log"),
        tddy_daemon_rpc::exec_tool::notification_relay::RelayTimings { retry: RELAY_RETRY },
    );
    accepted(
        call_on(
            &world.a,
            &world.orchestrator,
            RENEW_SESSION_WATCH,
            json!({ "watch_id": watch_id, "ttl_seconds": 3_600 }),
        )
        .await,
        RENEW_SESSION_WATCH,
    );

    // Then the log announces the host answering again, naming how long it had been unreachable
    let records = world.codebase_records_for(&world.on_b, HOST_B);
    assert_eq!(records.len(), 2, "the recovery is recorded: {records:?}");
    assert!(
        records[1].starts_with(&format!("codebase host {HOST_B} connected again after ")),
        "the recovery names the host and the away time: {:?}",
        records[1]
    );
}
