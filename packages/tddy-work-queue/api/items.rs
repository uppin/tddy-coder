//! The values of the edits of a queue's items, and where a queue is read and written.

use std::path::Path;
use std::sync::Arc;

use tddy_changeset_format::changeset::WorkItem;
use tddy_changeset_format::work_queue_store::WorkQueueStore;
use tddy_fs_contract::Fs;

/// The stack a session's own changeset records, read and written through the caller's filesystem.
pub struct SessionWorkQueue<'a> {
    pub fs: Arc<dyn Fs>,
    pub session_dir: &'a Path,
}

/// One record of a project's stack store, named by project and stack id: a stack addressed
/// directly, not through the session whose changeset names it.
pub struct StoredWorkQueue<'a> {
    pub store: &'a WorkQueueStore,
    pub project_id: &'a str,
    pub queue_id: &'a str,
}

/// Input for adding a work item. A struct rather than positional params since several
/// fields share the same `Option<String>` shape — grouping them removes the transposition risk.
pub struct AddWorkItemInput {
    pub title: String,
    pub description: String,
    pub branch_suggestion: Option<String>,
    pub parents: Vec<String>,
    /// Accepted but currently unused: `WorkItem` has no `child_recipe` field to carry it — the web
    /// client defaults to `"tdd"` at start-session time regardless.
    pub child_recipe: Option<String>,
}

/// Which of a node's metadata fields an update rewrites. A field left `None` is untouched, which is
/// how a caller edits a title without having to restate the description.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateWorkItemInput {
    pub node_id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub branch_suggestion: Option<String>,
}

/// What a deletion removed, and what it left behind.
///
/// `orphaned_branch` and `orphaned_session_id` are reported rather than cleaned up: deletion is a
/// *plan* operation, and silently deleting a branch or a child session would destroy work the
/// operator never asked to lose. Naming them lets the agent tell the operator what is now unowned.
#[derive(Debug, Clone, PartialEq)]
pub struct DeletedNode {
    pub node: WorkItem,
    /// Ids of the children that inherited the removed node's parents.
    pub reparented_children: Vec<String>,
    pub orphaned_branch: Option<String>,
    pub orphaned_session_id: Option<String>,
}

/// The facts about an existing pull request that a stack node is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdoptedPrFacts {
    pub pull_number: u64,
    pub title: String,
    pub body: String,
    pub head_branch: String,
    pub url: String,
    /// `WorkItem.pr_status.phase` vocabulary: `open` / `merged` / `closed`.
    pub phase: String,
}

/// How a node's branch takes its base's commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BaseSyncStrategy {
    /// Add a merge commit. The default: it rewrites no history, needs no force-push, and disturbs
    /// none of the review anchors on the node's open pull request.
    #[default]
    Merge,
    /// Replay the branch's own commits on top of the base. Rewrites history, so it force-pushes
    /// with a lease — the right trade only when the operator chooses it.
    Rebase,
}

impl BaseSyncStrategy {
    /// The wire vocabulary: `"merge"` (also what an unnamed strategy means) or `"rebase"`.
    #[must_use]
    pub fn from_wire(strategy: &str) -> Self {
        match strategy.trim() {
            "rebase" => Self::Rebase,
            _ => Self::Merge,
        }
    }
}

/// What a pull did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullBaseReport {
    /// `"merge"` or `"rebase"` — the strategy that actually ran.
    pub strategy: &'static str,
    /// False when the branch already contained every commit on its base, in which case nothing was
    /// committed and nothing was pushed.
    pub changed: bool,
    /// The branch's tip after the pull.
    pub head_sha: String,
    pub pushed: bool,
    /// Why the push failed, when it did. The local work landed regardless.
    pub push_error: Option<String>,
}

/// Which node pulls which base, and how: the strategy, and what to do with a dirty worktree.
pub struct PullBaseRequest<'a> {
    pub node_id: &'a str,
    pub base_branch: &'a str,
    pub strategy: BaseSyncStrategy,
    pub dirty_worktree_action: &'a str,
    pub commit_message: &'a str,
}

/// Which node repoints onto what: the node, the branch its base chain ends at when no parent
/// remains, and the target base a caller names.
pub struct RepointRequest<'a> {
    pub node_id: &'a str,
    pub default_branch: &'a str,
    pub target_base_branch: Option<&'a str>,
}

/// What `work_item_open_pr` asks for (`#queue-truth` 3/12): the item, and what the caller named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPrInput<'a> {
    pub item_id: &'a str,
    /// The PR's base; `None` — the item's line parent's branch, else the trunk.
    pub base: Option<&'a str>,
    /// `None` — the item's title.
    pub title: Option<&'a str>,
    /// `None` — the item's description.
    pub body: Option<&'a str>,
    pub draft: bool,
    /// The project's trunk (`master`), the base of a root item.
    pub trunk: &'a str,
    /// `owner/name`, for the PR's URL.
    pub repo: &'a str,
}
