//! Acceptance: a daemon given no worktree operations refuses the worktree tools by name and leaves
//! the worktree as it was — `ClearWorktree`, `DeleteWorktree` and `PushSessionBranch` are never
//! skipped quietly. The hosts of this package's suites are given none (`tests/support` installs them
//! only for the wiring part `whole/worktree-tests`).

#[path = "../../../tests/support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use support::{a_host, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT};
use tddy_rpc::Request;
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

/// Why every refusal here was given.
const NO_OPERATIONS: &str = "this daemon was given no worktree operations";

/// A host, the project's main session on it and a second session with a worktree of its own.
struct World {
    host: Host,
    main: String,
    other: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let host = a_host(HOST_A, &peers);
    let main = a_workspace_in(&host.daemon, THIS_PROJECT).await;
    host.make_project_home(&main);
    let other = a_workspace_in(&host.daemon, THIS_PROJECT).await;
    World { host, main, other }
}

impl World {
    /// The second session's worktree, holding a file git does not track.
    fn a_worktree_with_an_untracked_file(&self) -> (PathBuf, PathBuf) {
        let worktree = self.host.worktree_of(&self.other);
        let untracked = worktree.join("untracked.txt");
        std::fs::write(&untracked, "kept\n").unwrap();
        (worktree, untracked)
    }

    /// Why the main session's `tool` call was refused.
    async fn refusal_of(&self, tool: &str, args: serde_json::Value) -> String {
        let result = self
            .host
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.main.clone(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await;
        match result {
            Ok(response) => {
                let response = response.into_inner();
                assert!(
                    response.is_error,
                    "{tool} was answered: {}",
                    response.result_json
                );
                response.error_message
            }
            Err(status) => status.message().to_string(),
        }
    }
}

fn assert_refused_for_no_operations(refusal: &str) {
    assert!(
        refusal.contains(NO_OPERATIONS),
        "refused, but not for the missing operations: {refusal}"
    );
}

fn path_arg(path: &Path) -> serde_json::Value {
    serde_json::json!({ "path": path })
}

#[tokio::test]
async fn clearing_a_worktree_is_refused_and_nothing_is_removed() {
    // Given a session's worktree with an untracked file
    let world = a_world().await;
    let (worktree, untracked) = world.a_worktree_with_an_untracked_file();

    // When
    let refusal = world.refusal_of("ClearWorktree", path_arg(&worktree)).await;

    // Then
    assert_refused_for_no_operations(&refusal);
    assert!(untracked.exists(), "the untracked file was removed");
}

#[tokio::test]
async fn deleting_a_worktree_is_refused_and_the_worktree_stays() {
    // Given a session's worktree
    let world = a_world().await;
    let worktree = world.host.worktree_of(&world.other);

    // When
    let refusal = world
        .refusal_of("DeleteWorktree", path_arg(&worktree))
        .await;

    // Then
    assert_refused_for_no_operations(&refusal);
    assert!(worktree.is_dir(), "the worktree was deleted");
}

#[tokio::test]
async fn pushing_a_session_branch_is_refused() {
    // Given a session with a branch of its own
    let world = a_world().await;

    // When
    let refusal = world
        .refusal_of(
            "PushSessionBranch",
            serde_json::json!({ "session_id": world.other }),
        )
        .await;

    // Then
    assert_refused_for_no_operations(&refusal);
}
