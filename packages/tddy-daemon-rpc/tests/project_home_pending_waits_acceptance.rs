//! Acceptance: a pending wait is a visible, cancellable thing (`docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md`).
//!
//! The operator lists a project's pending waits and cancels one; the orchestrator's held
//! `WaitSessionWatchEvents` call answers `stopped` at once with the cause, and a wait whose window
//! passes with nothing to hand answers `timed_out` for the next call to re-arm.
//!
//! The host keeps a project notification log and session watches over it; the orchestrator's calls
//! are the real exec-tool calls its tddy-tools makes, and the operator's are the real
//! `project.ProjectService` calls the web makes.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

mod support;

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use support::{
    a_host_streaming_watches, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings;
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_service::proto::project::{
    CancelPendingWaitRequest, ListPendingWaitsRequest, ProjectService,
};
use tddy_session_lifecycle::test_util::{test_config, TEST_TOKEN, TEST_USER};

const WAIT_SESSION_WATCH_EVENTS: &str = "WaitSessionWatchEvents";
const CREATE_SESSION_WATCH: &str = "CreateSessionWatch";

const TIMINGS: WakeTimings = WakeTimings {
    settle: Duration::from_millis(50),
    min_gap: Duration::from_millis(200),
};
/// A lease no test outlives: the stream holds its watch for the whole test.
const A_HELD_LEASE: Duration = Duration::from_secs(15);
/// A window no test waits out: a call held this long answered for another reason.
const A_LONG_WINDOW_MS: u64 = 20_000;
/// A window a test waits out.
const A_SHORT_WINDOW_MS: u64 = 300;
/// Comfortably under [`A_LONG_WINDOW_MS`]: a call that answered within this did not wait it out.
const WELL_INSIDE_THE_WINDOW: Duration = Duration::from_secs(5);
/// Long enough for a spawned call to have registered its wait.
const A_HELD_CALL_TAKES_TO_REGISTER: Duration = Duration::from_millis(300);

struct World {
    a: Host,
    orchestrator: String,
    child: String,
    os_user: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _bus) = a_host_streaming_watches(HOST_A, &peers, TIMINGS, A_HELD_LEASE);
    let orchestrator = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&orchestrator);
    let child = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    let os_user = test_config()
        .os_user_for_github(TEST_USER)
        .expect("the test user maps to an OS user");
    World {
        a,
        orchestrator,
        child,
        os_user,
    }
}

impl World {
    async fn calls(&self, tool: &str, args: Value) -> ExecuteToolResponse {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.orchestrator.clone(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .expect("the exec-tool call is served")
            .into_inner()
    }

    /// A watch over the child's permission prompts, alive for an hour.
    async fn a_watch_of_the_childs_prompts(&self) -> String {
        let answer = self
            .calls(
                CREATE_SESSION_WATCH,
                json!({
                    "session_ids": [self.child],
                    "kinds": ["permission"],
                    "ttl_seconds": 3_600
                }),
            )
            .await;
        assert!(
            !answer.is_error,
            "the watch was refused: {}",
            answer.error_message
        );
        result_of(&answer)["watch_id"]
            .as_str()
            .expect("the watch has an id")
            .to_string()
    }

    /// One `WaitSessionWatchEvents` call with `args` besides `watch_ids`: the answer.
    async fn waits(&self, watch_id: &str, mut args: Value) -> Value {
        args["watch_ids"] = json!([watch_id]);
        let answer = self.calls(WAIT_SESSION_WATCH_EVENTS, args).await;
        assert!(
            !answer.is_error,
            "the wait was refused: {}",
            answer.error_message
        );
        result_of(&answer)
    }

    /// The project's pending waits, as the operator's web lists them: each as
    /// `{ wait_id, owner_session_id, os_user, watch_ids }`.
    async fn listed_waits(&self) -> Vec<Value> {
        self.a
            .daemon
            .list_pending_waits(Request::direct(ListPendingWaitsRequest {
                session_token: TEST_TOKEN.to_string(),
                project_id: THIS_PROJECT.to_string(),
            }))
            .await
            .expect("the listing is served")
            .into_inner()
            .waits
            .into_iter()
            .map(|wait| {
                json!({
                    "wait_id": wait.wait_id,
                    "owner_session_id": wait.owner_session_id,
                    "os_user": wait.os_user,
                    "watch_ids": wait.watch_ids,
                })
            })
            .collect()
    }

    /// The operator cancels `wait_id` of the project from the web.
    async fn cancels(&self, wait_id: &str) -> bool {
        self.a
            .daemon
            .cancel_pending_wait(Request::direct(CancelPendingWaitRequest {
                session_token: TEST_TOKEN.to_string(),
                project_id: THIS_PROJECT.to_string(),
                wait_id: wait_id.to_string(),
            }))
            .await
            .expect("the cancel is served")
            .into_inner()
            .cancelled
    }
}

fn result_of(answer: &ExecuteToolResponse) -> Value {
    serde_json::from_str(&answer.result_json).expect("the answer is JSON")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_operators_cancel_returns_the_held_call_answered_cancelled_by_the_user() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an orchestrator whose first call named its wait, now holding a fresh call on it
    let world = Arc::new(a_world().await);
    let watch_id = world.a_watch_of_the_childs_prompts().await;
    let first = world.waits(&watch_id, json!({ "timeout_ms": 0 })).await;
    let wait_id = first["wait_id"]
        .as_str()
        .expect("the answer names the wait its stream is")
        .to_string();
    let waiting = {
        let world = Arc::clone(&world);
        let watch_id = watch_id.clone();
        let wait_id = wait_id.clone();
        tokio::spawn(async move {
            world
                .waits(
                    &watch_id,
                    json!({ "stream_id": wait_id, "timeout_ms": A_LONG_WINDOW_MS }),
                )
                .await
        })
    };
    tokio::time::sleep(A_HELD_CALL_TAKES_TO_REGISTER).await;

    // When the operator cancels the wait from the web
    assert!(world.cancels(&wait_id).await, "the wait was cancelled");

    // Then the held call answers at once, cancelled by the user, and nothing is left pending
    let answer = tokio::time::timeout(WELL_INSIDE_THE_WINDOW, waiting)
        .await
        .expect("the held call never answered the cancel")
        .expect("the held call finished");
    assert_eq!(
        (
            answer["stopped"].clone(),
            answer["events"].clone(),
            answer["wait_id"].clone(),
            answer["other_wait_ids"].clone(),
        ),
        (
            json!({
                "wait_id": wait_id,
                "cause": "cancelled_by_user",
                "os_user": world.os_user.clone(),
            }),
            json!([]),
            json!(wait_id),
            json!([]),
        )
    );
    assert_eq!(world.listed_waits().await, Vec::<Value>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_work_queue_pane_lists_the_orchestrators_pending_wait_and_cancelling_empties_the_list()
{
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an orchestrator holding a wait over its child's prompts
    let world = Arc::new(a_world().await);
    let watch_id = world.a_watch_of_the_childs_prompts().await;
    let held = {
        let world = Arc::clone(&world);
        let watch_id = watch_id.clone();
        tokio::spawn(async move {
            world
                .waits(&watch_id, json!({ "timeout_ms": A_LONG_WINDOW_MS }))
                .await
        })
    };
    tokio::time::sleep(A_HELD_CALL_TAKES_TO_REGISTER).await;

    // When the operator lists the project's waits, then cancels the one wait
    let listed = world.listed_waits().await;
    assert_eq!(
        (
            listed.len(),
            listed[0]["owner_session_id"].clone(),
            listed[0]["watch_ids"].clone(),
            listed[0]["os_user"].clone(),
        ),
        (
            1,
            json!(world.orchestrator.clone()),
            json!([watch_id.clone()]),
            json!(world.os_user.clone()),
        )
    );
    let wait_id = listed[0]["wait_id"]
        .as_str()
        .expect("a wait is listed")
        .to_string();
    assert!(world.cancels(&wait_id).await, "the wait was cancelled");

    // Then the list is empty again, and the held call was answered the cancel
    assert_eq!(world.listed_waits().await, Vec::<Value>::new());
    let answer = tokio::time::timeout(WELL_INSIDE_THE_WINDOW, held)
        .await
        .expect("the held call never answered the cancel")
        .expect("the held call finished");
    assert_eq!(answer["stopped"]["cause"], json!("cancelled_by_user"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wait_whose_window_passes_with_nothing_to_hand_answers_timed_out() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an orchestrator's first call, which named its wait
    let world = a_world().await;
    let watch_id = world.a_watch_of_the_childs_prompts().await;
    let first = world.waits(&watch_id, json!({ "timeout_ms": 0 })).await;
    let wait_id = first["wait_id"]
        .as_str()
        .expect("the answer names the wait its stream is")
        .to_string();

    // When its next call's window passes with nothing to hand
    let answer = world
        .waits(
            &watch_id,
            json!({ "stream_id": wait_id, "timeout_ms": A_SHORT_WINDOW_MS }),
        )
        .await;

    // Then the answer says the wait timed out with nothing handed, and a still later call has
    // re-armed the wait under the same id, listed again for the operator
    assert_eq!(
        (
            answer["stopped"]["cause"].clone(),
            answer["stopped"]["wait_id"].clone(),
            answer["events"].clone(),
            answer["wait_id"].clone(),
        ),
        (
            json!("timed_out"),
            json!(wait_id.clone()),
            json!([]),
            json!(wait_id),
        )
    );
    let world = Arc::new(world);
    let held = {
        let world = Arc::clone(&world);
        let watch_id = watch_id.clone();
        let wait_id = wait_id.clone();
        tokio::spawn(async move {
            world
                .waits(
                    &watch_id,
                    json!({ "stream_id": wait_id, "timeout_ms": A_LONG_WINDOW_MS }),
                )
                .await
        })
    };
    tokio::time::sleep(A_HELD_CALL_TAKES_TO_REGISTER).await;
    let listed = world.listed_waits().await;
    assert_eq!(
        listed
            .iter()
            .map(|wait| wait["wait_id"].clone())
            .collect::<Vec<_>>(),
        vec![json!(wait_id)]
    );
    // The wait is cancelled to end the held call, so the test leaves nothing holding.
    assert!(world.cancels(&wait_id).await);
    let _ = tokio::time::timeout(WELL_INSIDE_THE_WINDOW, held)
        .await
        .expect("the held call never answered the cancel");
}
