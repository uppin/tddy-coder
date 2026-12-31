//! This crate behind the ports of its api.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_subagent_worktree_api::api::conversation_call::{BoxFuture, ConversationCalls};
use tddy_subagent_worktree_api::api::conversation_id::ConversationId;
use tddy_subagent_worktree_api::api::conversation_worktrees::{
    ConversationCall, ConversationCheckout, ConversationWorktreeSource, SessionConversations,
};
use tddy_subagent_worktree_api::api::diff::ConversationDiff;
use tddy_subagent_worktree_api::api::pull::{PullOutcome, PullRange, RangePullOutcome};
use tddy_subagent_worktree_api::api::worktree_error::WorktreeError;

use crate::change_facts::WorktreeChange;
use crate::conversation_calls::GitConversationCalls;
use crate::reset::{ResetTarget, WorktreeReset};
use crate::run::{call_root, ConversationRun};
use crate::sync::SyncOutcome;
use crate::worktree::{ConversationWorktree, ConversationWorktrees};

/// The [`ConversationWorktreeSource`] that keeps each conversation's work in a git worktree.
pub struct GitConversationWorktrees;

impl ConversationWorktreeSource for GitConversationWorktrees {
    fn of_session(
        &self,
        git: GitProgram,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        session_worktree: &Path,
        session_id: &str,
    ) -> Box<dyn SessionConversations> {
        Box::new(ConversationWorktrees::new(
            git,
            fs,
            session_worktree,
            session_id,
        ))
    }

    fn calls(
        &self,
        git: GitProgram,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Arc<dyn ConversationCalls> {
        Arc::new(GitConversationCalls::new(git, fs))
    }
}

fn checkout(worktree: ConversationWorktree) -> Arc<dyn ConversationCheckout> {
    Arc::new(worktree)
}

impl SessionConversations for ConversationWorktrees {
    fn existing<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn ConversationCheckout>>, WorktreeError>> {
        Box::pin(async move {
            let found = ConversationWorktrees::existing(self, conversation).await?;
            Ok(found.map(checkout))
        })
    }

    fn ensure<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Arc<dyn ConversationCheckout>, WorktreeError>> {
        Box::pin(async move {
            ConversationWorktrees::ensure(self, conversation)
                .await
                .map(checkout)
        })
    }

    fn open_call<'a>(
        &'a self,
        conversation: &'a ConversationId,
        tool_name: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn ConversationCall>, WorktreeError>> {
        Box::pin(async move {
            let (root, committer) = call_root(self, conversation, tool_name).await?;
            Ok(Box::new(OpenCall {
                root,
                committer,
                tool_name: tool_name.to_string(),
            }) as Box<dyn ConversationCall>)
        })
    }
}

/// A call whose root is chosen, holding the worktree a mutating one is committed in.
struct OpenCall {
    root: PathBuf,
    committer: Option<ConversationWorktree>,
    tool_name: String,
}

impl ConversationCall for OpenCall {
    fn root(&self) -> &Path {
        &self.root
    }

    fn finish<'a>(self: Box<Self>, result_json: &'a str) -> BoxFuture<'a, String> {
        Box::pin(async move {
            let Some(worktree) = self.committer else {
                return result_json.to_string();
            };
            // The tool has already run: a commit failure is reported beside its output, never
            // instead of it.
            let (change, commit_error) = match worktree.commit_changes(&self.tool_name).await {
                Ok(change) => (Some(change), None),
                Err(error) => (None, Some(error.to_string())),
            };
            ConversationRun {
                change,
                commit_error,
            }
            .merge(result_json)
        })
    }
}

impl ConversationCheckout for ConversationWorktree {
    fn root(&self) -> &Path {
        ConversationWorktree::root(self)
    }

    fn branch(&self) -> &str {
        ConversationWorktree::branch(self)
    }

    fn base(&self) -> &str {
        ConversationWorktree::base(self)
    }

    fn commit_changes<'a>(
        &'a self,
        subject: &'a str,
    ) -> BoxFuture<'a, Result<WorktreeChange, WorktreeError>> {
        Box::pin(ConversationWorktree::commit_changes(self, subject))
    }

    fn pull_into_caller(&self) -> BoxFuture<'_, Result<PullOutcome, WorktreeError>> {
        Box::pin(ConversationWorktree::pull_into_caller(self))
    }

    fn pull_range<'a>(
        &'a self,
        range: &'a PullRange,
        already_pulled: &'a BTreeSet<String>,
    ) -> BoxFuture<'a, Result<RangePullOutcome, WorktreeError>> {
        Box::pin(ConversationWorktree::pull_range(
            self,
            range,
            already_pulled,
        ))
    }

    fn reset_to<'a>(
        &'a self,
        target: &'a ResetTarget,
    ) -> BoxFuture<'a, Result<WorktreeReset, WorktreeError>> {
        Box::pin(ConversationWorktree::reset_to(self, target))
    }

    fn diff<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> BoxFuture<'a, Result<ConversationDiff, WorktreeError>> {
        Box::pin(ConversationWorktree::diff(self, from, to))
    }

    fn sync_with_caller(&self) -> BoxFuture<'_, Result<SyncOutcome, WorktreeError>> {
        Box::pin(ConversationWorktree::sync_with_caller(self))
    }

    fn remove(&self) -> BoxFuture<'_, Result<(), WorktreeError>> {
        Box::pin(ConversationWorktree::remove(self.clone()))
    }
}
