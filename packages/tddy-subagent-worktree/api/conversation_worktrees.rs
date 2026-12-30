//! The ports a caller holds a conversation's worktree through. The git work is the
//! implementation's; the wiring installs a [`ConversationWorktreeSource`].

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_git_exec_contract::GitProgram;

use crate::api::change_facts::WorktreeChange;
use crate::api::conversation_call::{BoxFuture, ConversationCalls};
use crate::api::conversation_id::ConversationId;
use crate::api::diff::ConversationDiff;
use crate::api::pull::{PullOutcome, PullRange, RangePullOutcome};
use crate::api::reset::{ResetTarget, WorktreeReset};
use crate::api::sync::SyncOutcome;
use crate::api::worktree_error::WorktreeError;

/// One conversation's worktree, on the branch that holds its commits.
pub trait ConversationCheckout: Send + Sync {
    /// Where the conversation's tools run.
    fn root(&self) -> &Path;
    /// The conversation's branch.
    fn branch(&self) -> &str;
    /// The commit the conversation started from.
    fn base(&self) -> &str;
    /// Commit everything changed since the last commit, with `subject`, and say what it was.
    fn commit_changes<'a>(
        &'a self,
        subject: &'a str,
    ) -> BoxFuture<'a, Result<WorktreeChange, WorktreeError>>;
    /// Apply every commit of the conversation to the session worktree, uncommitted.
    fn pull_into_caller(&self) -> BoxFuture<'_, Result<PullOutcome, WorktreeError>>;
    /// Apply each commit of `range` not in `already_pulled`, oldest first.
    fn pull_range<'a>(
        &'a self,
        range: &'a PullRange,
        already_pulled: &'a BTreeSet<String>,
    ) -> BoxFuture<'a, Result<RangePullOutcome, WorktreeError>>;
    /// Take the worktree back to `target`.
    fn reset_to<'a>(
        &'a self,
        target: &'a ResetTarget,
    ) -> BoxFuture<'a, Result<WorktreeReset, WorktreeError>>;
    /// What the conversation changed between two of its commits.
    fn diff<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> BoxFuture<'a, Result<ConversationDiff, WorktreeError>>;
    /// Merge the session worktree's current files into the conversation's branch.
    fn sync_with_caller(&self) -> BoxFuture<'_, Result<SyncOutcome, WorktreeError>>;
    /// Remove the worktree, its branch and its base ref.
    fn remove(&self) -> BoxFuture<'_, Result<(), WorktreeError>>;
}

/// The conversation worktrees of one session worktree.
pub trait SessionConversations: Send + Sync {
    /// The conversation's worktree if it has one; never creates anything.
    fn existing<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn ConversationCheckout>>, WorktreeError>>;
    /// The conversation's worktree, created on first use.
    fn ensure<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Arc<dyn ConversationCheckout>, WorktreeError>>;
    /// Choose where one tool call of `conversation` runs, creating its worktree for a mutating one.
    fn open_call<'a>(
        &'a self,
        conversation: &'a ConversationId,
        tool_name: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn ConversationCall>, WorktreeError>>;
}

/// One tool call: run it at [`Self::root`], then [`Self::finish`] it.
pub trait ConversationCall: Send + Sync {
    /// Where the call runs.
    fn root(&self) -> &Path;
    /// Commit what a mutating call changed; the result as the caller should see it.
    fn finish<'a>(self: Box<Self>, result_json: &'a str) -> BoxFuture<'a, String>;
}

/// Makes the two ports for a session worktree, over the caller's git and filesystem.
pub trait ConversationWorktreeSource: Send + Sync {
    /// The conversation worktrees of the session `session_id` on `session_worktree`.
    fn of_session(
        &self,
        git: GitProgram,
        fs: Arc<dyn Fs>,
        session_worktree: &Path,
        session_id: &str,
    ) -> Box<dyn SessionConversations>;
    /// The conversation rule around a jail's relayed calls.
    fn calls(&self, git: GitProgram, fs: Arc<dyn Fs>) -> Arc<dyn ConversationCalls>;
}
