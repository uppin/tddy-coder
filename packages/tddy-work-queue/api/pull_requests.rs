//! What the orchestrator's PR-inspection tools are answered.

use tddy_github_api::api::pr_api::{CheckRun, PrFile, PrIssueComment, PrReview, PrState};

/// The latest review state a single reviewer left.
///
/// A reviewer can submit many reviews on one PR; only the last one is their standing position, so
/// the earlier ones are folded away rather than reported as separate rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewerState {
    pub author: String,
    pub state: String,
}

/// One review-comment thread: a root comment plus its replies, in the order they were written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrReviewThread {
    pub path: String,
    pub line: Option<u64>,
    pub diff_hunk: String,
    pub comments: Vec<PrThreadComment>,
}

/// One comment inside a thread. The anchor (`path`, `line`, `diff_hunk`) lives on the thread, so it
/// is not repeated per comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrThreadComment {
    pub author: String,
    pub body: String,
    pub created_at: String,
}

/// One pull request as `work_pr_read` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrReadView {
    pub number: u64,
    pub url: String,
    pub title: String,
    pub body: String,
    pub state: PrState,
    pub base_branch: String,
    pub head_branch: String,
    pub head_sha: String,
    pub mergeable: Option<bool>,
    pub mergeable_state: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub reviews: Vec<ReviewerState>,
    pub checks: Vec<CheckRun>,
    /// `None` unless the caller asked for the file list — a large PR's files would otherwise
    /// dominate the agent's context.
    pub files: Option<Vec<PrFile>>,
}

/// A PR's review feedback, split by kind.
///
/// Carries no thread-resolution state: `isResolved` exists only on GraphQL's `reviewThreads`, and
/// emitting a guessed value would be worse than omitting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrCommentsView {
    pub reviews: Vec<PrReview>,
    pub threads: Vec<PrReviewThread>,
    pub conversation: Vec<PrIssueComment>,
}

/// What the agent may choose about a search. The repository is not among these — it is supplied by
/// the caller from the orchestrator's own remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSearchInput {
    pub text: Option<String>,
    pub state: String,
    pub author: Option<String>,
    pub base: Option<String>,
    pub limit: u32,
}
