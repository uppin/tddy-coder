//! Closing a session that holds a clone-placed conversation's worktree
//! (docs/ft/daemon/session-liveness.md § Closing a session): the preview lists it as its own, and a
//! confirmed close removes it with its branch and base ref.
//!
//! The host has git conversation worktrees installed, as the composition root installs them, so
//! these live in a wiring part beside `close_session`. Serial: the tmux socket directory is
//! process-wide environment.

#[path = "../../../tests/support/mod.rs"]
mod support;
#[path = "../../../tests/tmux_agent_support/mod.rs"]
mod tmux_agent_support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_service::proto::session::{
    CloseSessionDirtyFile, CloseSessionStepKind, CloseSessionWorktreeOwner,
};
use tddy_subagent_worktree::{
    ConversationWorktree, ConversationWorktrees, GitConversationWorktrees,
};
use tddy_subagent_worktree_api::api::conversation_id::ConversationId;
use tmux_agent_support::{a_daemon_with_a_private_tmux_installing, TmuxAgentDaemon};

fn a_dirty(path: &str, change: &str) -> CloseSessionDirtyFile {
    CloseSessionDirtyFile {
        path: path.to_string(),
        change: change.to_string(),
    }
}

async fn a_daemon_with_git_conversation_worktrees() -> TmuxAgentDaemon {
    a_daemon_with_a_private_tmux_installing(|host| {
        host.with_conversation_worktrees(Arc::new(GitConversationWorktrees))
            .with_host_worktrees(Arc::new(
                tddy_worktree_service::host_worktrees::GitHostWorktrees,
            ))
    })
    .await
}

/// The conversation a session's subagent works in, in a worktree and branch of its own.
const CONVERSATION: &str = "explore";

/// A clone-placed conversation of `session_id`, its worktree cut inside the session's worktree as
/// the subagent route cuts it.
async fn a_conversation_worktree_of(
    daemon: &TmuxAgentDaemon,
    session_id: &str,
) -> ConversationWorktree {
    ConversationWorktrees::new(
        tddy_workspace_bins::git_stub::git_program(),
        Arc::new(tddy_fs_testing::DiskFs),
        daemon.recorded_worktree_of(session_id),
        session_id,
    )
    .ensure(&ConversationId::parse(CONVERSATION).unwrap())
    .await
    .expect("the conversation's worktree is cut")
}

#[tokio::test]
#[serial_test::serial]
async fn the_preview_lists_a_conversation_worktree_with_its_dirty_files() {
    // Given a running session whose subagent left a file in its conversation's worktree
    let daemon = a_daemon_with_git_conversation_worktrees().await;
    let (session_id, _name) = daemon.a_running_tmux_session().await;
    let conversation = a_conversation_worktree_of(&daemon, &session_id).await;
    std::fs::write(conversation.root().join("findings.md"), "found\n").unwrap();

    // When
    let preview = daemon.previews_closing(&session_id).await;

    // Then the conversation's worktree is listed as its own, with the file, beside the session's
    let listed: Vec<(
        CloseSessionWorktreeOwner,
        String,
        String,
        Vec<CloseSessionDirtyFile>,
    )> = preview
        .worktrees
        .iter()
        .map(|worktree| {
            (
                worktree.owner(),
                worktree.owner_id.clone(),
                worktree.path.clone(),
                worktree.dirty_files.clone(),
            )
        })
        .collect();
    assert_eq!(
        (listed, preview.needs_confirmation),
        (
            vec![
                (
                    CloseSessionWorktreeOwner::Conversation,
                    CONVERSATION.to_string(),
                    conversation.root().to_string_lossy().into_owned(),
                    vec![a_dirty("findings.md", "untracked")],
                ),
                (
                    CloseSessionWorktreeOwner::Session,
                    String::new(),
                    daemon.recorded_worktree_of(&session_id),
                    Vec::new(),
                ),
            ],
            true
        )
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_confirmed_close_removes_a_conversation_worktree_with_its_branch_and_base_ref() {
    // Given a session with a dirty conversation worktree, and its preview
    let daemon = a_daemon_with_git_conversation_worktrees().await;
    let (session_id, _name) = daemon.a_running_tmux_session().await;
    let conversation = a_conversation_worktree_of(&daemon, &session_id).await;
    std::fs::write(conversation.root().join("findings.md"), "found\n").unwrap();
    let base_ref = format!("refs/tddy/subagent-base/{session_id}/{CONVERSATION}");
    let preview = daemon.previews_closing(&session_id).await;

    // When the close confirms it
    let events = daemon
        .closes_confirming(&session_id, &preview.fingerprint)
        .await;

    // Then the conversation's worktree, its branch and its base ref are gone
    assert_eq!(
        (
            events.outcome().ok,
            events.done_steps().contains(&(
                CloseSessionStepKind::Remove,
                conversation.root().to_string_lossy().into_owned()
            )),
            conversation.root().exists(),
            daemon.project_has_branch(conversation.branch()),
            daemon.project_has_ref(&base_ref),
        ),
        (true, true, false, false, false),
        "{events:?}"
    );
}
