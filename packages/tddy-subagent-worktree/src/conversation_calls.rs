//! [`ConversationCalls`] over git: each conversation's calls run in its own worktree.

use std::path::Path;
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_subagent_worktree_api::api::conversation_call::{
    BoxFuture, ConversationCallRefused, ConversationCalls, PreparedCall,
};

use crate::conversation_id::ConversationId;
use crate::run::ConversationRun;
use crate::tool_effect::ToolEffect;
use crate::worktree::{ConversationWorktrees, WorktreeError};

/// The [`ConversationCalls`] that keeps each conversation's work in a git worktree.
pub struct GitConversationCalls {
    git: GitProgram,
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl GitConversationCalls {
    pub fn new(git: GitProgram, fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { git, fs }
    }

    fn worktrees(&self, session_worktree: &Path, session_id: &str) -> ConversationWorktrees {
        ConversationWorktrees::new(
            self.git.clone(),
            self.fs.clone(),
            session_worktree,
            session_id,
        )
    }
}

impl ConversationCalls for GitConversationCalls {
    fn prepare<'a>(
        &'a self,
        session_worktree: &'a Path,
        session_id: &'a str,
        conversation_id: &'a str,
        tool_name: &'a str,
    ) -> BoxFuture<'a, Result<PreparedCall, ConversationCallRefused>> {
        Box::pin(async move {
            let conversation = ConversationId::parse(conversation_id)
                .map_err(|unsafe_id| ConversationCallRefused::UnsafeId(unsafe_id.to_string()))?;
            let worktrees = self.worktrees(session_worktree, session_id);
            let not_prepared =
                |error: WorktreeError| ConversationCallRefused::WorktreeNotPrepared {
                    conversation: conversation.to_string(),
                    reason: error.to_string(),
                };
            let (root, commits) = match ToolEffect::of(tool_name) {
                ToolEffect::ReadOnly => {
                    let existing = worktrees
                        .existing(&conversation)
                        .await
                        .map_err(not_prepared)?;
                    let root = match existing {
                        Some(worktree) => worktree.root().to_path_buf(),
                        None => worktrees.session_worktree().to_path_buf(),
                    };
                    (root, false)
                }
                ToolEffect::Mutating => {
                    let worktree = worktrees
                        .ensure(&conversation)
                        .await
                        .map_err(not_prepared)?;
                    (worktree.root().to_path_buf(), true)
                }
            };
            Ok(PreparedCall {
                conversation_id: conversation_id.to_string(),
                tool_name: tool_name.to_string(),
                root,
                commits,
            })
        })
    }

    fn finish<'a>(
        &'a self,
        session_worktree: &'a Path,
        session_id: &'a str,
        call: PreparedCall,
        result_json: &'a str,
    ) -> BoxFuture<'a, String> {
        Box::pin(async move {
            if !call.commits {
                return result_json.to_string();
            }
            // The tool has already run: a commit failure is reported beside its output, never
            // instead of it.
            let (change, commit_error) =
                match self.commit(session_worktree, session_id, &call).await {
                    Ok(change) => (Some(change), None),
                    Err(error) => (None, Some(error)),
                };
            ConversationRun {
                output: (),
                change,
                commit_error,
            }
            .merge(result_json)
        })
    }
}

impl GitConversationCalls {
    async fn commit(
        &self,
        session_worktree: &Path,
        session_id: &str,
        call: &PreparedCall,
    ) -> Result<crate::WorktreeChange, String> {
        let conversation = ConversationId::parse(&call.conversation_id)
            .map_err(|unsafe_id| unsafe_id.to_string())?;
        let worktree = self
            .worktrees(session_worktree, session_id)
            .existing(&conversation)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("conversation {conversation}: its worktree is gone"))?;
        worktree
            .commit_changes(&call.tool_name)
            .await
            .map_err(|error| error.to_string())
    }
}
