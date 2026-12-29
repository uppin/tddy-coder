//! The git implementation of the `ConversationCalls` port, around the real tool engine.
//!
//! Feature: docs/ft/coder/managed-codebase-subagents.md

use pretty_assertions::assert_eq;
use tddy_subagent_worktree::GitConversationCalls;
use tddy_subagent_worktree_api::api::conversation_call::ConversationCalls;
use tddy_task::TaskRegistry;
use tddy_tool_engine::execute_tool;
use tddy_workspace_bins::git_stub::git_program;

const SESSION_ID: &str = "sandbox-conversation-1";

/// A subagent conversation's mutating call runs in that conversation's own worktree, not in the
/// session worktree, and its result carries the change.
#[tokio::test]
async fn a_conversations_call_runs_in_the_conversations_worktree() {
    // Given a session worktree that is a git checkout
    let tmp = tempfile::tempdir().unwrap();
    let worktree = tmp.path().join("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    for args in [
        &["init", "-q", "-b", "master"][..],
        &["config", "user.email", "developer@example.com"][..],
        &["config", "user.name", "Developer"][..],
        &["commit", "-q", "--allow-empty", "-m", "initial"][..],
    ] {
        let status = git_program()
            .command()
            .args(args)
            .current_dir(&worktree)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
    let calls = GitConversationCalls::new(git_program(), tddy_fs_testing::disk_fs());

    // When a conversation writes through the port
    let call = calls
        .prepare(&worktree, SESSION_ID, "explore", "Write")
        .await
        .expect("the conversation's worktree is prepared");
    let outcome = execute_tool(
        &tddy_fs_testing::DiskFs,
        &call.root,
        "Write",
        r#"{"path":"a.txt","contents":"a\n"}"#,
        &TaskRegistry::new(),
        SESSION_ID,
    )
    .await;
    let result_json = calls
        .finish(&worktree, SESSION_ID, call, &outcome.result_json)
        .await;

    // Then
    let result: serde_json::Value = serde_json::from_str(&result_json).unwrap();
    assert_eq!(
        (
            worktree
                .join("tmp/subagent-worktrees/explore/a.txt")
                .exists(),
            worktree.join("a.txt").exists(),
            result["worktreeChange"]["files"].clone(),
        ),
        (
            true,
            false,
            serde_json::json!({ "created": 1, "updated": 0, "removed": 0 })
        )
    );
}
