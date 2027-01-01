//! The PR-stack DAG an orchestrator session carries, and the operations that maintain it.
//!
//! A data model of its own, unrelated to [`super::model::Changeset`] beyond being stored
//! alongside it — which is why it was the first seam the 964-line file offered.

use super::model::{GithubPrStatus, PrInternalStatus};
use std::collections::BTreeMap;
use tddy_workflow::ids::WorkflowState;

/// PR-stack DAG carried by the ORCHESTRATOR session's changeset.
/// Each node is a child PR session reference.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkQueue {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub nodes: Vec<WorkItem>,
    /// Armed merges and propagations (`#workqueue` 13/14) — at most one per item. Evaluated live,
    /// fired by `#workqueue` 14/14.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schedules: Vec<Schedule>,
    /// How many times the queue has been written: 1 when its session creates it, one more on every
    /// write after, whoever makes it. Stored with the queue, so it never goes back — a reader holding
    /// two copies keeps the higher. `0` is a queue that was never stored.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub revision: u64,
    /// The queue's most recent changes to daemon-set item state (`#queue-truth` 1/12), oldest first,
    /// at most [`MAX_RECENT_QUEUE_CHANGES`]. Written in the same write as the state they describe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<QueueChange>,
    /// What the queue's owner set to hold items back (`#queue-truth` 6/12); none when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<QueueLimits>,
}

/// Limits a queue's owner sets (`#queue-truth` 6/12), each optional: an item whose needs are met is
/// **held** while one is reached. Holds are readiness, never enforcement.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QueueLimits {
    /// How many items may have checks queued or running at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci_slots: Option<u32>,
    /// How many of the queue's sessions may be running at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_cap: Option<u32>,
    /// The least free disk a host must have to start an item's session on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_floor_bytes: Option<u64>,
}

/// How many [`QueueChange`]s a queue keeps (`#queue-truth` 1/12).
pub const MAX_RECENT_QUEUE_CHANGES: usize = 200;

/// One change to an item's daemon-set state (`#queue-truth` 1/12): which signal of which item moved
/// from what to what, in which revision of the queue, and which source wrote it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QueueChange {
    /// The queue revision the change was written in.
    pub revision: u64,
    pub at_unix_ms: u64,
    pub item_id: String,
    /// The signal's key (`session.lifecycle`, …).
    pub key: String,
    /// The signal's text before the change; `None` when it was not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The signal's text after the change; `None` when it was cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// The source that wrote it (`session-lifecycle`, …).
    pub source: String,
}

/// State tddy keeps on an item for itself (`#queue-truth` 1/12) — apart from the agent's and the
/// user's [`WorkItemBadge`]s, which no source of tddy writes and which no agent tool can reach here.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemSignal {
    /// Unique on the item; namespaced by what it describes (`session.lifecycle`, `pr.checks`, …).
    pub key: String,
    pub text: String,
    pub tone: BadgeTone,
    /// The source that set it (`session-lifecycle`, …).
    pub source: String,
    /// When the signal took its current text.
    pub since_unix_ms: u64,
}

fn is_zero(revision: &u64) -> bool {
    *revision == 0
}

/// What a schedule fires.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScheduleKind {
    Merge {
        #[serde(default)]
        skip_review: bool,
    },
    Propagate,
}

/// A merge or propagation armed on a work item.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Schedule {
    pub item_id: String,
    pub kind: ScheduleKind,
    /// ISO-8601, stamped by whoever arms it; empty until then.
    #[serde(default)]
    pub armed_at: String,
    #[serde(default)]
    pub armed_by: String,
    /// How an armed merge merges (`#queue-truth` 2/12); `None` — a schedule armed before the method
    /// was recorded — merges as [`MergeMethod::Squash`]. Unused by a propagation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_method: Option<MergeMethod>,
}

/// How a pull request is merged (`#queue-truth` 2/12): GitHub's `merge_method`. Squash unless the
/// merge names another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    #[default]
    Squash,
    Merge,
    Rebase,
}

impl MergeMethod {
    /// The method GitHub's `name` (`squash`, `merge` or `rebase`) stands for; `None` for any other.
    pub fn from_github(name: &str) -> Option<Self> {
        match name {
            "squash" => Some(Self::Squash),
            "merge" => Some(Self::Merge),
            "rebase" => Some(Self::Rebase),
            _ => None,
        }
    }

    /// The method a caller named: squash when it named none (`None` or blank), else GitHub's name —
    /// anything other than `squash`, `merge` or `rebase` is refused, naming what was given.
    pub fn named(name: Option<&str>) -> Result<Self, String> {
        match name.map(str::trim).filter(|name| !name.is_empty()) {
            None => Ok(Self::Squash),
            Some(name) => Self::from_github(name).ok_or_else(|| {
                format!("merge_method must be 'squash', 'merge' or 'rebase', not '{name}'")
            }),
        }
    }

    /// GitHub's name for it: `squash`, `merge` or `rebase`.
    pub fn as_github(self) -> &'static str {
        match self {
            Self::Squash => "squash",
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }
}

/// A single node in the PR-stack DAG.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkItem {
    /// Stable planner-assigned id (e.g. "n1"). Exists before a child session is materialized.
    pub node_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Suggested git branch name (e.g. "feature/auth-token-store").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_suggestion: Option<String>,
    /// Actual branch once the child worktree is created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Child session id once materialized; None while only planned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Parent NODE ids (not session ids). Empty = root off stack base; >1 = DAG.
    #[serde(default)]
    pub parents: Vec<String>,
    /// Reuses existing GithubPrStatus; phase values: "planned"|"open"|"merged"|"closed"|"error".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr_status: Option<GithubPrStatus>,
    /// Coarse mirror of child session WorkflowState for orchestrator dashboards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_state: Option<WorkflowState>,
    /// Action-needed signal, orthogonal to `pr_status` (which mirrors GitHub reality).
    /// Auto-derived from git + GitHub, or set by the agent as an override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_status: Option<PrInternalStatus>,
    /// Where this node reads in the operator's list — a fact independent of `parents`.
    ///
    /// The dependency graph says which node builds on which; this says how the operator wants the
    /// rows laid out. Deriving the second from the first means a merge, a repoint or a re-parenting
    /// silently moves a row nobody touched. `None` is a stack written before the field existed; the
    /// next write to that stack numbers every node (see `WorkQueue::display_order`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_order: Option<u32>,
    /// An existing pull request assigned to this item (`#workqueue` 6/14). Its head branch is the
    /// item's `branch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<AssignedPr>,
    /// tddy sessions linked to this item, in link order (`#workqueue` 6/14). A linked session is
    /// *addressed* by the queue: it may read it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_sessions: Vec<LinkedSession>,
    /// Free-form tags the agent or the user put on this item (`#workqueue` 7/14); the queue view
    /// filters by them. Deduplicated, in the order given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// Keyed markers with a short text and a tone (`#workqueue` 7/14); a key is unique on the item.
    /// Apart from the derived `internal_status`, which tddy owns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<WorkItemBadge>,
    /// The items whose behaviour this one needs (`#workqueue` 9/14) — stored dependency edges, set by
    /// the agent or the user and acyclic. Not `parents` (git: where to cut and rebase).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// The files this item carries (`#workqueue` work item files). The list is queue data — the
    /// bytes live in the session directory's `work-queue-files/<node_id>/` tree, and a spawned
    /// session receives every entry as a start attachment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<WorkItemFile>,
    /// This item is a **group** (`#pr-groups` 1/5): its member items, in reading order. A group owns
    /// no PR and no branch of its own; its status is rolled up from its members.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<WorkItemGroup>,
    /// The group item this item is a member of (`#pr-groups` 1/5). An item is a member of at most
    /// one group, and a group is never a member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_of: Option<String>,
    /// What tddy itself knows about the item (`#queue-truth` 1/12), one per key — set by the
    /// daemon's sources through the queue's state door, never by an agent's badge tools.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<ItemSignal>,
    /// The question the queue's owner put to the operator about this item (`#queue-truth` 9/12),
    /// while unanswered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_question: Option<OperatorQuestion>,
    /// The operator's answers about this item, oldest first (`#queue-truth` 9/12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decisions: Vec<ItemDecision>,
    /// The worktree the item's session works in, as last measured (`#queue-truth` 10/12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<ItemWorktree>,
}

/// A question the queue's owner asks the operator about an item (`#queue-truth` 9/12).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperatorQuestion {
    pub question: String,
    pub options: Vec<QuestionOption>,
    /// The id of the option the owner recommends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommendation: Option<String>,
    #[serde(default)]
    pub rationale: String,
    pub asked_at_unix_ms: u64,
    pub asked_by: String,
}

/// One answer the operator may choose.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QuestionOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub detail: String,
}

/// The operator's answer to an [`OperatorQuestion`], kept on the item and mirrored into its PR's
/// `## Decisions`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemDecision {
    pub question: String,
    pub chosen: QuestionOption,
    /// The option the owner recommended, when there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended: Option<String>,
    pub decided_by: String,
    pub decided_at_unix_ms: u64,
    /// Whether the decision is in the PR body yet; a failed mirror is retried on the next write.
    #[serde(default)]
    pub mirrored: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_error: Option<String>,
}

/// Where an item's session works, and whether that worktree may be cleaned (`#queue-truth` 10/12).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemWorktree {
    /// The daemon instance holding the worktree; empty for the queue's own host.
    #[serde(default)]
    pub host: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    pub measured_at_unix_ms: u64,
    pub cleanup: WorktreeCleanup,
}

/// Whether a worktree may be cleaned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorktreeCleanup {
    /// Its session still runs.
    InUse,
    /// Uncommitted changes.
    Dirty,
    /// Commits its branch's remote does not have.
    Unpushed,
    /// Nothing would be lost by removing it.
    CleanAndPushed,
    /// It is gone.
    Removed,
}

/// A group's members: its stacks, in order, then its free (unstacked) members.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorkItemGroup {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stacks: Vec<GroupStack>,
    /// Member item ids that belong to no stack, in reading order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free: Vec<String>,
}

/// One linear stack of a group.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GroupStack {
    /// GitHub's number for the stack when it is registered (`gh stack link`); `None` for a stack
    /// the queue knows only as a line of items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    /// Member item ids, bottom first.
    #[serde(default)]
    pub members: Vec<String>,
}

/// One file a work item carries. The basename is the item's store name — one flat level per item,
/// so no client-supplied value ever becomes more than one path segment — and the size is what the
/// store wrote, recorded so every queue reader sizes the row without a stat.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorkItemFile {
    pub basename: String,
    pub size_bytes: u64,
}

/// How a badge is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BadgeTone {
    Info,
    Success,
    Warning,
    Danger,
}

/// A keyed badge on an item.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorkItemBadge {
    pub key: String,
    pub text: String,
    pub tone: BadgeTone,
}

/// The pull request assigned to an item.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AssignedPr {
    pub number: u64,
    pub url: String,
    pub head_branch: String,
}

/// A tddy session linked to an item.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinkedSession {
    pub session_id: String,
    /// The daemon holding the session; empty for the queue's own host.
    #[serde(default)]
    pub daemon_instance_id: String,
}

impl WorkItem {
    /// Whether this item is a group (`#pr-groups` 1/5).
    pub fn is_group(&self) -> bool {
        self.group.is_some()
    }

    /// A node is "skipped" when its PR has been merged.
    pub fn is_skipped(&self) -> bool {
        self.pr_status
            .as_ref()
            .map(|s| s.phase == "merged")
            .unwrap_or(false)
    }
}

impl WorkQueue {
    /// Find a node by node_id.
    pub fn node(&self, node_id: &str) -> Option<&WorkItem> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }

    /// The group item `item_id` is a member of, when it is one and that group exists.
    pub fn group_of(&self, item_id: &str) -> Option<&WorkItem> {
        let group_id = self.node(item_id)?.member_of.as_deref()?;
        self.node(group_id).filter(|group| group.is_group())
    }
    /// The order the stack's rows are *read* in: node ids sorted by their persisted
    /// [`WorkItem::display_order`], falling back to [`WorkQueue::topo_order`] for the nodes that carry
    /// none.
    ///
    /// Never fails, because this is a render path: a list the operator cannot see is a worse answer
    /// than a list in an imperfect order. A cycle — which [`WorkQueue::topo_order`] refuses — degrades
    /// the tie-break to the order the nodes are declared in, and no node is ever dropped.
    ///
    /// The sort key is `(display_order, topological index, node id)`. So a stack where every node is
    /// numbered reads strictly in the persisted order; a stack where none is reads exactly what
    /// [`WorkQueue::topo_order`] returns; and a half-numbered stack — which has no coherent total order
    /// of its own — puts the numbered rows first, in their numbers, and the rest behind them
    /// topologically.
    ///
    /// That half-numbered case is an internal invariant of this sort key rather than a state any
    /// caller reaches: every write numbers whatever it finds unnumbered, and this function's only
    /// production caller runs after that numbering inside the same atomic update. The web
    /// deliberately does **not** mirror it — `orderWorkItems` falls back to topological order
    /// *wholesale* for a half-numbered plan (D25), because interleaving real positions with invented
    /// ones can render a child above its parent. Aligning the two would be a decision, not a tidy-up.
    #[must_use]
    pub fn display_order(&self) -> Vec<String> {
        let (topo, complete) = self.topo_order_partial();
        let topo_index: BTreeMap<String, usize> = if complete {
            topo.into_iter().zip(0..).collect()
        } else {
            BTreeMap::new()
        };

        let mut ordered: Vec<&WorkItem> = self.nodes.iter().collect();
        ordered.sort_by_key(|node| {
            (
                node.display_order.unwrap_or(u32::MAX),
                // A cycle leaves `topo_index` empty, so every node falls back to where it is
                // declared — an order, rather than an error the caller cannot render.
                topo_index
                    .get(&node.node_id)
                    .copied()
                    .unwrap_or_else(|| self.declaration_index_of(&node.node_id)),
                node.node_id.as_str(),
            )
        });
        ordered.iter().map(|n| n.node_id.clone()).collect()
    }

    /// Where a node sits in the `nodes` array — the tie-break [`WorkQueue::display_order`] falls back to
    /// when the DAG cannot be sorted.
    fn declaration_index_of(&self, node_id: &str) -> usize {
        self.nodes
            .iter()
            .position(|n| n.node_id == node_id)
            .unwrap_or(usize::MAX)
    }

    /// Effective base origin refs for a node, skipping merged ancestors.
    /// Returns `origin/<branch>` for each nearest non-skipped ancestor across all `parents`,
    /// or `[stack_bottom_base.to_string()]` when all parents are merged/absent.
    ///
    /// Only a parent that owns a real `branch` contributes a ref: a branch is the only thing a
    /// worktree can be created from, and a node id (or a planner's `branch_suggestion`) names no
    /// ref that exists. Use [`WorkQueue::base_ref_for_spawn`] when a branchless parent must be a hard
    /// refusal rather than a silent omission.
    pub fn effective_base_refs(&self, node_id: &str, stack_bottom_base: &str) -> Vec<String> {
        let Some(node) = self.node(node_id) else {
            return vec![stack_bottom_base.to_string()];
        };
        let refs: Vec<String> = node
            .parents
            .iter()
            .filter_map(|parent_id| self.node(parent_id))
            .filter(|parent| !parent.is_skipped())
            .filter_map(|parent| parent.branch.as_deref())
            .map(|branch| format!("origin/{branch}"))
            .collect();
        if refs.is_empty() {
            vec![stack_bottom_base.to_string()]
        } else {
            refs
        }
    }
}

impl WorkQueue {
    /// The Kahn sort [`WorkQueue::display_order`] sorts by, without the error type: the ordered
    /// node ids so far, and whether every node was orderable (a cycle stops the sort early).
    /// The `topo_order` and `base_ref_for_spawn` the callers see are the implementation's
    /// `WorkQueueGraph` trait, which turns the incomplete sort into the workflow error — this
    /// is the one they share, public so the trait implementation can reach it.
    pub fn topo_order_partial(&self) -> (Vec<String>, bool) {
        use std::collections::VecDeque;

        // In-degree = number of parents that exist as nodes in this stack.
        let known: std::collections::HashSet<&str> =
            self.nodes.iter().map(|n| n.node_id.as_str()).collect();
        let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
        // children[parent] = nodes that depend on `parent`.
        let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for node in &self.nodes {
            in_degree.entry(node.node_id.as_str()).or_insert(0);
            for parent in &node.parents {
                if known.contains(parent.as_str()) {
                    *in_degree.entry(node.node_id.as_str()).or_insert(0) += 1;
                    children
                        .entry(parent.as_str())
                        .or_default()
                        .push(node.node_id.as_str());
                }
            }
        }

        let mut queue: VecDeque<&str> = in_degree
            .iter()
            .filter(|(_, &d)| d == 0)
            .map(|(&id, _)| id)
            .collect();
        let mut order: Vec<String> = Vec::with_capacity(self.nodes.len());
        while let Some(id) = queue.pop_front() {
            order.push(id.to_string());
            if let Some(deps) = children.get(id) {
                for &child in deps {
                    let d = in_degree.get_mut(child).expect("child has in-degree entry");
                    *d -= 1;
                    if *d == 0 {
                        queue.push_back(child);
                    }
                }
            }
        }

        let complete = order.len() == self.nodes.len();
        (order, complete)
    }
}
