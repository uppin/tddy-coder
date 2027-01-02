//! Acceptance: a host that was given no exec tools refuses, by name, what only they can do. This
//! crate's own suites may not name the tool engine, so their hosts have none.

mod support;

use std::sync::Arc;

use support::{a_workspace_in, InProcessPeers, HOST_A, THIS_PROJECT};
use tddy_rpc::{Code, Request, Status};
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

/// The refusal of the project main's call of `tool_name`.
async fn the_mains_call_is_refused(tool_name: &str, args: serde_json::Value) -> Status {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _operator_home) = support::a_host_with_operator_home(HOST_A, &peers);
    let main = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&main);
    a.daemon
        .execute_tool(Request::direct(ExecuteToolRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: main,
            tool_name: tool_name.to_string(),
            args_json: args.to_string(),
            daemon_instance_id: String::new(),
            conversation_id: String::new(),
        }))
        .await
        .expect_err("a host with no exec tools refuses the call")
}

#[tokio::test]
async fn a_mains_project_home_tool_is_refused_naming_it() {
    // When the project's main lists the project's sessions
    let refusal = the_mains_call_is_refused("ListProjectSessions", serde_json::json!({})).await;

    // Then it is refused, naming what the host cannot do
    assert_eq!(
        (refusal.code(), refusal.message()),
        (
            Code::FailedPrecondition,
            "this host has no exec tools installed, so it cannot run ListProjectSessions"
        )
    );
}

#[tokio::test]
async fn an_orchestrators_read_is_refused_naming_the_reach() {
    // When the project's main reads a file of its own worktree
    let refusal = the_mains_call_is_refused("Read", serde_json::json!({ "path": "x" })).await;

    // Then it is refused, naming what the host cannot do
    assert_eq!(
        (refusal.code(), refusal.message()),
        (
            Code::FailedPrecondition,
            "this host has no exec tools installed, so it cannot read in an orchestrator's reach"
        )
    );
}
