//! A subagent conversation's call on a sandboxed workspace session, as the jail receives it.
//!
//! The jail finds a conversation's root itself, from the `conversation_id` it is sent, and the
//! conversation's worktree exists only from its first write. So a call that is told to run in the
//! conversation before that write would run in a directory that is not there. The root the
//! conversation rule chose has to decide what the jail is sent, and this is the seam that holds
//! both sides of that: `LocalExecTools::run_exec_tool_locally`, with a jail that records the
//! request it is handed. (The runner's own side — `conversation_root::tool_root` — is covered by
//! `tddy-sandbox-runner`; a real jail is not started here, so this proves what reaches it rather
//! than what the OS sandbox then does.)
//!
//! Feature: docs/ft/coder/managed-codebase-subagents.md

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tddy_git_exec_contract::GitProgram;
use tddy_subagent_worktree_api::api::conversation_call::{BoxFuture, ConversationCalls};
use tddy_subagent_worktree_api::api::conversation_id::ConversationId;
use tddy_subagent_worktree_api::api::conversation_worktrees::{
    ConversationCall, ConversationCheckout, ConversationWorktreeSource, SessionConversations,
};
use tddy_subagent_worktree_api::api::layout::SUBAGENT_WORKTREES_DIR;
use tddy_subagent_worktree_api::api::worktree_error::WorktreeError;

use super::workspace_sandbox_roster_dispatch_unit_tests::{
    a_sandboxed_workspace_session, SeededWorkspace,
};
use super::*;

const CONVERSATION: &str = "explore";

/// The conversation rule's choice of root and nothing else: the session worktree until a
/// conversation's first `Write`, its own directory from then on. No git runs.
#[derive(Default)]
struct FirstWriteRoots {
    written: Arc<AtomicBool>,
}

impl ConversationWorktreeSource for FirstWriteRoots {
    fn of_session(
        &self,
        _git: GitProgram,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        session_worktree: &Path,
        _session_id: &str,
    ) -> Box<dyn SessionConversations> {
        Box::new(RootsOfASession {
            written: Arc::clone(&self.written),
            session_worktree: session_worktree.to_path_buf(),
        })
    }

    fn calls(
        &self,
        _git: GitProgram,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Arc<dyn ConversationCalls> {
        unimplemented!("these suites relay no call out of a jail")
    }
}

struct RootsOfASession {
    written: Arc<AtomicBool>,
    session_worktree: PathBuf,
}

impl SessionConversations for RootsOfASession {
    fn existing<'a>(
        &'a self,
        _conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn ConversationCheckout>>, WorktreeError>> {
        unimplemented!("these suites only run tool calls")
    }

    fn ensure<'a>(
        &'a self,
        _conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Arc<dyn ConversationCheckout>, WorktreeError>> {
        unimplemented!("these suites only run tool calls")
    }

    fn open_call<'a>(
        &'a self,
        conversation: &'a ConversationId,
        tool_name: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn ConversationCall>, WorktreeError>> {
        if tool_name == "Write" {
            self.written.store(true, Ordering::SeqCst);
        }
        let root = if self.written.load(Ordering::SeqCst) {
            self.session_worktree
                .join(SUBAGENT_WORKTREES_DIR)
                .join(conversation.to_string())
        } else {
            self.session_worktree.clone()
        };
        Box::pin(async move { Ok(Box::new(CallAt(root)) as Box<dyn ConversationCall>) })
    }
}

struct CallAt(PathBuf);

impl ConversationCall for CallAt {
    fn root(&self) -> &Path {
        &self.0
    }

    fn finish<'a>(self: Box<Self>, result_json: &'a str) -> BoxFuture<'a, String> {
        Box::pin(async move { result_json.to_string() })
    }
}

/// A sandboxed workspace session on a host that chooses conversations' roots with
/// [`FirstWriteRoots`].
async fn a_sandboxed_session_with_conversations() -> SeededWorkspace {
    let mut workspace = a_sandboxed_workspace_session(true).await;
    workspace.service = workspace
        .service
        .with_conversation_worktrees(Arc::new(FirstWriteRoots::default()));
    workspace
}

impl SeededWorkspace {
    /// One call of the `explore` conversation, as an `ExecuteTool` request would carry it.
    async fn conversation_calls(&self, tool: &str, args: serde_json::Value) {
        let request = ExecuteToolRequest {
            session_id: self.session_id.clone(),
            conversation_id: CONVERSATION.to_string(),
            tool_name: tool.to_string(),
            args_json: args.to_string(),
            ..Default::default()
        };
        let answered = self
            .service
            .run_exec_tool_locally(&request, self.sessions_base(), &self.worktree, "testdev")
            .await;
        assert!(
            !answered.is_error,
            "the call must run: {}",
            answered.error_message
        );
    }
}

#[tokio::test]
async fn a_read_before_the_conversations_first_write_is_sent_to_the_jail_for_the_session_root() {
    // Given
    let workspace = a_sandboxed_session_with_conversations().await;

    // When
    workspace
        .conversation_calls("Read", serde_json::json!({ "path": "README.md" }))
        .await;

    // Then
    assert_eq!(workspace.sandbox.conversations(), vec![String::new()]);
}

#[tokio::test]
async fn a_call_after_the_conversations_first_write_is_sent_to_the_jail_for_its_worktree() {
    // Given
    let workspace = a_sandboxed_session_with_conversations().await;
    workspace
        .conversation_calls(
            "Write",
            serde_json::json!({ "path": "new.rs", "contents": "pub fn new() {}\n" }),
        )
        .await;

    // When
    workspace
        .conversation_calls("Read", serde_json::json!({ "path": "new.rs" }))
        .await;

    // Then
    assert_eq!(
        workspace.sandbox.conversations(),
        vec![CONVERSATION.to_string(), CONVERSATION.to_string()]
    );
}
