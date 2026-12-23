//! Acceptance: an orchestrator's `activity` watch follows the tool calls of the sessions it
//! watches — one event per call, when the call ends, narrowed by the `activity` filter — and a
//! session nothing watches records nothing (`docs/dev/1-WIP/2026-11-30-watch-any-activity.md`).
//!
//! The host keeps a project notification log and session watches over it. The child's calls are
//! reported through the real `ReportAgentActivity` hook RPC, so the record, the on-demand publish
//! and the watch delivery are the daemon's own; the orchestrator's calls are the real exec-tool
//! calls its tddy-tools makes.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_watching_sessions, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_rpc::Request;
use tddy_service::proto::activity::{ActivityService as _, ReportAgentActivityRequest};
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::test_util::{test_config, TEST_TOKEN, TEST_USER};

const CREATE_SESSION_WATCH: &str = "CreateSessionWatch";
const WAIT_SESSION_WATCH_EVENTS: &str = "WaitSessionWatchEvents";

/// A window a quiet watch answers inside, without outliving the test.
const A_SHORT_WINDOW_MS: u64 = 300;
const TTL_SECONDS: u64 = 3_600;
const HOOK_TOKEN: &str = "hook-token-for-activity";

struct World {
    a: Host,
    /// The project's main session: an orchestrator.
    orchestrator: String,
    /// Two sessions of the project, each a claude-cli agent with a hook token.
    child: String,
    other_child: String,
    os_user: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _bus) = a_host_watching_sessions(HOST_A, &peers);
    let orchestrator = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&orchestrator);
    let child = a_hooked_claude_session(&a).await;
    let other_child = a_hooked_claude_session(&a).await;
    let os_user = test_config()
        .os_user_for_github(TEST_USER)
        .expect("the test user maps to an OS user");
    World {
        a,
        orchestrator,
        child,
        other_child,
        os_user,
    }
}

/// One session of the project, running claude-cli, with the hook token its reports carry.
async fn a_hooked_claude_session(host: &Host) -> String {
    let session_id = a_workspace_in(&host.daemon, THIS_PROJECT).await;
    let dir =
        tddy_core::session_lifecycle::unified_session_dir_path(host.sessions.path(), &session_id);
    let mut meta = tddy_core::read_session_metadata(&dir).unwrap();
    meta.session_type = Some("claude-cli".to_string());
    meta.hook_token = Some(HOOK_TOKEN.to_string());
    tddy_core::session_metadata::write_session_metadata(&dir, &meta).unwrap();
    session_id
}

impl World {
    async fn call(&self, caller: &str, tool: &str, args: Value) -> ExecuteToolResponse {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: caller.to_string(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .expect("the exec tool answers")
            .into_inner()
    }

    /// One tool call of `session_id`, reported as its hook reports it: it starts, and it ends.
    async fn a_tool_call_ends(&self, session_id: &str, call_id: &str, result: &str) {
        let service = self.a.daemon.activity_service();
        for (event, result_json, is_error) in [
            ("PreToolUse", String::new(), false),
            ("PostToolUse", result.to_string(), false),
        ] {
            let answer = service
                .report_agent_activity(Request::direct(ReportAgentActivityRequest {
                    session_id: session_id.to_string(),
                    hook_token: HOOK_TOKEN.to_string(),
                    os_user: self.os_user.clone(),
                    event: event.to_string(),
                    tool_name: "Bash".to_string(),
                    input_json: json!({ "command": "./step" }).to_string(),
                    result_json,
                    is_error,
                    error_message: String::new(),
                    tool_use_id: call_id.to_string(),
                }))
                .await
                .expect("the hook report is taken");
            assert!(
                answer.get_ref().ok,
                "the hook report was refused: {:?}",
                answer.get_ref()
            );
        }
    }

    /// An `activity` watch of `session_id`, with the filter `activity` names.
    async fn an_activity_watch_of(
        &self,
        caller: &str,
        session_id: &str,
        activity: Value,
    ) -> String {
        let answer = self
            .call(
                caller,
                CREATE_SESSION_WATCH,
                json!({
                    "session_ids": [session_id],
                    "kinds": ["activity"],
                    "activity": activity,
                    "ttl_seconds": TTL_SECONDS,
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
            .expect("the watch answers its id")
            .to_string()
    }

    /// One wait over `watch_id`, answering whatever its short window holds.
    async fn one_wait(&self, caller: &str, watch_id: &str) -> Value {
        let answer = self
            .call(
                caller,
                WAIT_SESSION_WATCH_EVENTS,
                json!({
                    "watch_ids": [watch_id],
                    "timeout_ms": A_SHORT_WINDOW_MS,
                }),
            )
            .await;
        assert!(
            !answer.is_error,
            "the wait was refused: {}",
            answer.error_message
        );
        result_of(&answer)
    }
}

fn result_of(answer: &ExecuteToolResponse) -> Value {
    serde_json::from_str(&answer.result_json).expect("the answer is JSON")
}

// ── the watch and its filter ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn an_activity_watch_delivers_the_calls_end_its_filter_names() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an orchestrator whose watch of its child asks for `activity`, narrowed to REPORT: lines
    let world = a_world().await;
    let watch_id = world
        .an_activity_watch_of(
            &world.orchestrator,
            &world.child,
            json!({ "text": "^REPORT:" }),
        )
        .await;

    // When two of the child's tool calls end — one printing a REPORT: line, one not
    world
        .a_tool_call_ends(&world.child, "call-1", "compiling\nREPORT: n3 green\n")
        .await;
    world
        .a_tool_call_ends(&world.child, "call-2", "compiling\nnothing to report\n")
        .await;

    // Then the wait returns the report line's call, and only it, carrying its notice
    let answer = world.one_wait(&world.orchestrator, &watch_id).await;
    assert!(answer.get("stopped").is_none(), "the wait was not stopped");
    let events = answer["events"].as_array().expect("the events");
    assert_eq!(events.len(), 1, "only the filtered call is delivered");
    assert_eq!(events[0]["kind"], json!("activity"));
    assert_eq!(
        events[0]["record"]["activity"]["output"],
        json!("compiling\nREPORT: n3 green\n")
    );
    assert_eq!(events[0]["record"]["activity"]["input"], json!("./step"));
    assert_eq!(
        events[0]["record"]["activity"]["status"],
        json!("completed")
    );
}

#[tokio::test]
async fn a_session_nothing_asks_the_activity_of_records_nothing() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a watch over `other_child` that narrows by nothing: any recorded call of it would be
    // delivered — and a third session no watch names at all
    let world = a_world().await;
    let bystander = a_hooked_claude_session(&world.a).await;
    let other_watch = world
        .an_activity_watch_of(&world.orchestrator, &world.other_child, json!({}))
        .await;

    // When the bystander's tool call ends
    world
        .a_tool_call_ends(&bystander, "call-1", "REPORT: done\n")
        .await;

    // Then the watch over the other child is handed nothing: no watch asks for the bystander's
    // activity, so its call's end was never recorded
    let answer = world.one_wait(&world.orchestrator, &other_watch).await;
    assert_eq!(
        answer["stopped"]["cause"],
        json!("timed_out"),
        "nothing waited"
    );
    assert_eq!(answer["events"].as_array().unwrap().len(), 0);

    // And a call of a watched session, ending the same way, is delivered — the same watch,
    // asked for, gets its record
    world
        .a_tool_call_ends(&world.other_child, "call-2", "REPORT: n4 green\n")
        .await;
    let answer = world.one_wait(&world.orchestrator, &other_watch).await;
    let events = answer["events"].as_array().expect("the events");
    assert_eq!(events.len(), 1, "the watched call's end was recorded");
    assert_eq!(
        events[0]["record"]["activity"]["output"],
        json!("REPORT: n4 green\n")
    );
}

#[tokio::test]
async fn a_watch_whose_activity_filter_is_no_regular_expression_is_refused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an orchestrator asking for an activity filter whose text is no regex
    let world = a_world().await;
    let answer = world
        .call(
            &world.orchestrator,
            CREATE_SESSION_WATCH,
            json!({
                "session_ids": [world.child],
                "kinds": ["activity"],
                "activity": { "text": "REPORT:(" },
                "ttl_seconds": TTL_SECONDS,
            }),
        )
        .await;

    // Then the watch is refused, saying why, and none is kept
    assert!(answer.is_error);
    assert!(
        answer.error_message.contains("regular expression"),
        "the refusal names the bad text: {}",
        answer.error_message
    );
}
