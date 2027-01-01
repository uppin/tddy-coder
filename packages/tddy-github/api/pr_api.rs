//! The pull-request values and traits of the GitHub REST surface — the resolved references, the
//! live states, the lifecycle and insight traits, and the pure parsers of the remote URL. The
//! real client that implements the traits stays in `tddy-github`.
//!
//! Every error these traits report is the workflow error of `tddy-session-store`'s interface, the
//! one every layer of the workflow reports through.

use tddy_session_store_api::api::error::WorkflowError;

/// Resolved open PR reference.
#[derive(Debug, Clone)]
pub struct PrRef {
    pub number: u64,
    pub head_sha: String,
    pub base_branch: String,
    pub url: String,
}

/// Live GitHub state of a PR, surfaced on the PR-Stack Chat Screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Merged,
    Closed,
    Draft,
}

/// A PR (open, merged, or closed) resolved by head branch, with its derived state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrView {
    pub number: u64,
    pub url: String,
    pub state: PrState,
}

/// Outcome of resolving a PR by head branch.
///
/// The distinction between [`Self::NotFound`] and [`Self::Unavailable`] is the point: a lookup that
/// could not be performed (no credential, rate limit, transport error) must never read as "this
/// branch has no PR" — that silent conflation is why a live open PR stayed invisible on the
/// PR-Stack screen. Because every outcome is a value, a lookup can never fail the caller's RPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrLookupOutcome {
    /// A PR (open, merged, or closed) exists for the head branch.
    Found(PrView),
    /// GitHub was queried and reported no PR for the head branch.
    NotFound,
    /// The lookup could not be performed; carries an operator-facing reason.
    Unavailable(String),
}

/// Qualify a head branch as GitHub's `head` filter requires: `owner:branch`.
///
/// `GET /repos/{owner}/{repo}/pulls?head=…` **ignores** an unqualified value rather than rejecting
/// it, returning the repository's whole PR list — so an unqualified head makes `arr.first()` an
/// arbitrary, unrelated PR. `repo` is `owner/name`; only the owner segment prefixes the head.
///
/// An already-qualified head is returned unchanged (qualifying twice matches nothing), and a `repo`
/// with no owner segment yields the bare branch — inventing an owner would query another repository.
#[must_use]
pub fn qualified_head(repo: &str, branch: &str) -> String {
    if branch.contains(':') {
        return branch.to_string();
    }
    match repo.split_once('/') {
        Some((owner, _)) if !owner.is_empty() => format!("{owner}:{branch}"),
        _ => branch.to_string(),
    }
}

/// Derive the displayed `PrState` from GitHub's PR fields.
///
/// A closed PR with a `merged_at` timestamp is merged; a closed PR without one was closed
/// unmerged. An open PR marked `draft` is a draft; otherwise it is open.
pub fn pr_state_from_github(state: &str, merged_at: Option<&str>, draft: bool) -> PrState {
    match state {
        "closed" if merged_at.is_some() => PrState::Merged,
        "closed" => PrState::Closed,
        _ if draft => PrState::Draft,
        _ => PrState::Open,
    }
}

/// Abstraction over GitHub REST PR operations. Allows stubbing in tests.
pub trait GithubPrApi: Send + Sync {
    /// Find open PR whose head matches `head_branch` (format: `owner:branch`).
    fn get_open_pr(&self, head_branch: &str) -> Result<Option<PrRef>, WorkflowError>;

    /// Find the PR (open, merged, or closed) whose head matches `head_branch`, with its derived
    /// state. `head_branch` may be a bare branch — implementations qualify it (see
    /// [`qualified_head`]).
    ///
    /// Every outcome is a value, including "could not look up" ([`PrLookupOutcome::Unavailable`]),
    /// so a display-path caller can degrade the PR field without failing its own call.
    fn get_pr_by_head(&self, head_branch: &str) -> PrLookupOutcome;

    /// Merge PR by number with a merge commit; returns the merge commit SHA.
    fn merge_pr(&self, number: u64) -> Result<String, WorkflowError>;

    /// Merge PR by number the way `merge_method` names — GitHub's `squash`, `merge` or `rebase`
    /// (`#queue-truth` 2/12); returns the resulting commit's SHA. An implementation that cannot
    /// choose the method refuses rather than merging another way.
    fn merge_pr_with(&self, number: u64, merge_method: &str) -> Result<String, WorkflowError> {
        Err(WorkflowError::WriteFailed(format!(
            "merge_pr_with: this GitHub cannot merge #{number} by {merge_method}"
        )))
    }

    /// PATCH the base branch of an open PR.
    fn patch_pr_base(&self, number: u64, new_base: &str) -> Result<(), WorkflowError>;

    /// Create a new PR; returns the PR number.
    fn create_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, WorkflowError>;

    /// Open a **draft** PR from `head` onto `base`; returns its number (`#queue-truth` 3/12). An
    /// implementation that cannot open a draft refuses rather than opening a ready one.
    fn create_draft_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        _body: &str,
    ) -> Result<u64, WorkflowError> {
        Err(WorkflowError::WriteFailed(format!(
            "create_draft_pr: this GitHub cannot open a draft PR of {head} onto {base} ({title})"
        )))
    }

    /// Disable auto-merge on a PR (e.g. after repoint to avoid premature merge).
    fn disable_auto_merge(&self, number: u64) -> Result<(), WorkflowError>;

    /// Close a PR without merging (PATCH `{"state":"closed"}`).
    fn close_pr(&self, number: u64) -> Result<(), WorkflowError>;
}

/// One pull request in full, as `GET /repos/{repo}/pulls/{number}` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrDetail {
    pub number: u64,
    pub url: String,
    pub title: String,
    pub body: String,
    pub state: PrState,
    pub base_branch: String,
    pub head_branch: String,
    pub head_sha: String,
    /// The merge commit, once merged — `null` before.
    pub merge_commit_sha: Option<String>,
    /// GitHub reports `null` while it is still computing mergeability.
    pub mergeable: Option<bool>,
    pub mergeable_state: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
}

/// One file a PR touches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrFile {
    pub path: String,
    /// GitHub's own vocabulary: `added` / `modified` / `removed` / `renamed` / …
    pub status: String,
}

/// One check run against a PR's head commit.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckRun {
    /// GitHub's check-run id (`0` where a caller built one without it).
    pub id: u64,
    pub name: String,
    /// Whether the run is queued, running or done.
    pub status: CheckStatus,
    /// `success` / `failure` / `neutral` / `cancelled` / `timed_out` / `action_required`, or
    /// empty while the run is still in progress.
    pub conclusion: String,
    /// ISO-8601, once the run started.
    pub started_at: Option<String>,
    /// ISO-8601, once the run completed.
    pub completed_at: Option<String>,
    /// The run's page (logs and annotations).
    pub details_url: String,
}

/// A check run's lifecycle, as GitHub's `status` field names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckStatus {
    #[default]
    Queued,
    InProgress,
    Completed,
}

/// One submitted review on a PR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrReview {
    /// GitHub's review id — what a reply or a dismissal addresses.
    pub id: u64,
    pub author: String,
    /// `APPROVED` / `CHANGES_REQUESTED` / `COMMENTED` / `DISMISSED`.
    pub state: String,
    pub body: String,
    pub submitted_at: String,
}

/// One review comment anchored to a diff position.
///
/// `id` and `in_reply_to_id` are what make thread reconstruction possible: the REST API returns a
/// flat list, and a thread is a root comment plus every comment whose `in_reply_to_id` chains back
/// to it. There is deliberately no `resolved` field — thread resolution is exposed only by the
/// GraphQL API, and inventing the value here would be a guess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrReviewComment {
    pub id: u64,
    pub in_reply_to_id: Option<u64>,
    pub author: String,
    pub body: String,
    pub path: String,
    /// `None` for a comment on an outdated diff position.
    pub line: Option<u64>,
    pub diff_hunk: String,
    pub created_at: String,
}

/// One conversation (issue-level) comment on a PR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrIssueComment {
    /// GitHub's comment id — what an edit or a reaction addresses.
    pub id: u64,
    pub author: String,
    pub body: String,
    pub created_at: String,
}

/// A PR search, always scoped to one repository.
///
/// `repo` is set by the caller from the orchestrator's own remote, never by the agent — a search is
/// a read of *this* repository's PRs, not a way to reach another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSearchQuery {
    pub repo: String,
    /// Free text matched against title and body; `None` matches every PR in scope.
    pub text: Option<String>,
    /// `open` / `closed` / `merged` / `all`.
    pub state: String,
    pub author: Option<String>,
    pub base: Option<String>,
    pub limit: u32,
}

/// One search hit.
///
/// `GET /search/issues` reports no head or base branch, so neither is present here: a caller that
/// needs the branches follows up with [`GithubPrInsightApi::get_pr`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSearchHit {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub author: String,
    pub url: String,
    pub updated_at: String,
}

/// Reads that let an operator inspect a pull request, plus the one write that keeps a stack node's
/// title and body in step with its PR.
///
/// A **sibling** of [`GithubPrApi`] rather than more methods on it: the eight hand-written fakes
/// that implement `GithubPrApi` today care only about lifecycle operations, and widening that trait
/// would force every one of them to grow stubs for reads it never exercises.
pub trait GithubPrInsightApi: Send + Sync {
    /// `GET /repos/{repo}/pulls/{number}`.
    fn get_pr(&self, number: u64) -> Result<PrDetail, WorkflowError>;

    /// `GET /repos/{repo}/pulls/{number}/files`.
    fn list_pr_files(&self, number: u64) -> Result<Vec<PrFile>, WorkflowError>;

    /// `GET /repos/{repo}/commits/{head_sha}/check-runs`.
    fn list_check_runs(&self, head_sha: &str) -> Result<Vec<CheckRun>, WorkflowError>;

    /// `GET /repos/{repo}/pulls/{number}/reviews`.
    fn list_reviews(&self, number: u64) -> Result<Vec<PrReview>, WorkflowError>;

    /// `GET /repos/{repo}/pulls/{number}/comments` — diff-anchored review comments, flat.
    fn list_review_comments(&self, number: u64) -> Result<Vec<PrReviewComment>, WorkflowError>;

    /// `GET /repos/{repo}/issues/{number}/comments` — conversation comments.
    fn list_issue_comments(&self, number: u64) -> Result<Vec<PrIssueComment>, WorkflowError>;

    /// `GET /search/issues` with `repo:` and `is:pr` qualifiers.
    fn search_prs(&self, query: &PrSearchQuery) -> Result<Vec<PrSearchHit>, WorkflowError>;

    /// `PATCH /repos/{repo}/pulls/{number}` with whichever of title/body is present.
    fn patch_pr_title_body(
        &self,
        number: u64,
        title: Option<&str>,
        body: Option<&str>,
    ) -> Result<(), WorkflowError>;
}

/// Extract `owner/repo` from a git remote URL (SSH or HTTPS).
///
/// Handles:
/// - `git@github.com:owner/repo.git`
/// - `https://github.com/owner/repo.git`
/// - `https://github.com/owner/repo`
pub fn owner_repo_from_remote_url(remote_url: &str) -> Option<String> {
    let url = remote_url.trim();
    // SSH: git@github.com:owner/repo.git
    if let Some(rest) = url.strip_prefix("git@github.com:") {
        let owner_repo = rest.trim_end_matches(".git");
        if owner_repo.contains('/') {
            return Some(owner_repo.to_string());
        }
        return None;
    }
    // HTTPS: https://github.com/owner/repo[.git]
    if let Some(rest) = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
    {
        let owner_repo = rest.trim_end_matches(".git").trim_end_matches('/');
        if owner_repo.contains('/') {
            return Some(owner_repo.to_string());
        }
        return None;
    }
    None
}
