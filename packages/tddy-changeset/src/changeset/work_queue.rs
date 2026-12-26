//! The PR-stack DAG an orchestrator session carries, and the operations that maintain it.
//!
//! A data model of its own, unrelated to [`super::model::Changeset`] beyond being stored
//! alongside it — which is why it was the first seam the 964-line file offered.

use super::io::read_changeset_on;
use super::model::{GithubPrStatus, PrInternalStatus};
use crate::error::WorkflowError;
use crate::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tddy_fs_contract::Fs;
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

    /// Kahn topological sort over node_id/parents relationships.
    /// Returns ordered list of node_ids (leaves last). Cycle → WorkflowError::ChangesetInvalid.
    pub fn topo_order(&self) -> Result<Vec<String>, WorkflowError> {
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

        if order.len() != self.nodes.len() {
            return Err(WorkflowError::ChangesetInvalid(format!(
                "cycle detected in PR-stack DAG: only {} of {} nodes orderable",
                order.len(),
                self.nodes.len()
            )));
        }
        Ok(order)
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
        let topo_index: BTreeMap<String, usize> = self
            .topo_order()
            .map(|order| order.into_iter().zip(0..).collect())
            .unwrap_or_default();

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

    /// Resolve the base ref a child worktree for `node_id` must branch off.
    ///
    /// Enforces bottom-up ordering first: if any non-merged parent owns no `branch`, spawning is
    /// refused with a `ChangesetInvalid` error naming that parent, because there is no ref to base
    /// onto. Merged parents are skipped, not required. A parent's child *session* plays no part in
    /// this decision — a branch can be built on whether or not a session is still attached to it
    /// (see [`resolve_stack_node_branch`], which hydrates a node's branch from its child session
    /// when the node itself never recorded one).
    ///
    /// Otherwise returns the nearest non-merged ancestor's `origin/<branch>` (the first
    /// `effective_base_refs` entry), or `stack_bottom_base` for a root node or a node whose
    /// parents are all merged.
    pub fn base_ref_for_spawn(
        &self,
        node_id: &str,
        stack_bottom_base: &str,
    ) -> Result<String, WorkflowError> {
        if let Some(node) = self.node(node_id) {
            for parent_id in &node.parents {
                if let Some(parent) = self.node(parent_id) {
                    if !parent.is_skipped() && parent.branch.is_none() {
                        return Err(WorkflowError::ChangesetInvalid(format!(
                            "cannot spawn node '{node_id}': non-merged parent '{parent_id}' has no branch to base onto yet"
                        )));
                    }
                }
            }
        }

        let refs = self.effective_base_refs(node_id, stack_bottom_base);
        Ok(refs
            .into_iter()
            .next()
            .unwrap_or_else(|| stack_bottom_base.to_string()))
    }
}

/// The work queue a session owns, read from its own directory (`<session_dir>/work-queue.yaml`).
///
/// `Ok(None)` when the session owns none — a queue is created only when a session is started with
/// one (`#workqueue` 5/14).
pub fn read_session_stack(
    fs: Arc<dyn Fs>,
    session_dir: &Path,
) -> Result<Option<WorkQueue>, WorkflowError> {
    let (queues, session_id) = queues_of(fs, session_dir)?;
    queues
        .read(&session_id)
        .map(|record| record.map(|record| record.queue))
        .map_err(queue_error)
}

/// Atomically update the work queue a session owns, under the record's lock. A session that owns
/// none is refused with [`NO_WORK_QUEUE_HINT`](crate::session_work_queue::NO_WORK_QUEUE_HINT): no write
/// creates a queue.
pub fn update_stack_atomic(
    fs: Arc<dyn Fs>,
    orchestrator_session_dir: &Path,
    f: impl FnOnce(&mut WorkQueue),
) -> Result<(), WorkflowError> {
    let (queues, session_id) = queues_of(fs, orchestrator_session_dir)?;
    queues.update(&session_id, f).map(drop).map_err(queue_error)
}

fn queues_of(
    fs: Arc<dyn Fs>,
    session_dir: &Path,
) -> Result<(SessionWorkQueues, String), WorkflowError> {
    let not_a_session_dir = || {
        WorkflowError::PlanDirInvalid(format!(
            "{} is not a session directory under <base>/sessions/",
            session_dir.display()
        ))
    };
    let session_id = session_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(not_a_session_dir)?;
    let sessions_dir = session_dir
        .parent()
        .filter(|p| p.ends_with("sessions"))
        .ok_or_else(not_a_session_dir)?;
    Ok((SessionWorkQueues::with_fs(sessions_dir, fs), session_id))
}

fn queue_error(e: SessionWorkQueueError) -> WorkflowError {
    WorkflowError::ChangesetInvalid(e.to_string())
}

/// Link a stack node to its materialized child session (set session_id + branch).
pub fn link_work_item_to_session(
    fs: Arc<dyn Fs>,
    orchestrator_session_dir: &Path,
    node_id: &str,
    child_session_id: &str,
    branch: Option<String>,
) -> Result<(), WorkflowError> {
    update_stack_atomic(fs, orchestrator_session_dir, |stack| {
        if let Some(node) = stack.nodes.iter_mut().find(|n| n.node_id == node_id) {
            node.session_id = Some(child_session_id.to_string());
            if let Some(b) = branch {
                node.branch = Some(b);
            }
        }
    })
}

/// Resolve the branch a stack node stands on: the branch the node recorded itself, falling back
/// to the branch recorded by its child session's changeset — the spawn-recorded child first,
/// then the linked sessions (`#workqueue` 6/14) in link order.
///
/// The node's own record is authoritative — a session is only a fallback route to the same
/// answer, for a node linked before its branch was known (or an older manifest). Each link is
/// read from its session directory under `sessions_root`, and whatever is not there — a session
/// on another host, a branchless or deleted one — is skipped, with no host comparison: session
/// ids are unique across the fleet, so a local directory with the id is that session. A node
/// with no branch and no reachable session resolves to `None`, never an error, because a
/// deleted session must not un-resolve stack progression.
pub fn resolve_stack_node_branch(
    fs: &dyn Fs,
    sessions_root: &Path,
    node: &WorkItem,
) -> Option<String> {
    if let Some(branch) = node.branch.clone() {
        return Some(branch);
    }
    let branch_of = |session_id: &str| {
        let child_dir =
            crate::session_lifecycle::unified_session_dir_path(sessions_root, session_id);
        read_changeset_on(fs, &child_dir).ok()?.branch
    };
    if let Some(session_id) = node.session_id.as_deref() {
        if let Some(branch) = branch_of(session_id) {
            return Some(branch);
        }
    }
    node.linked_sessions
        .iter()
        .find_map(|linked| branch_of(&linked.session_id))
}

/// Read an orchestrator session's stack with every node's `branch` hydrated via
/// [`resolve_stack_node_branch`], so branch-gated decisions (spawn ordering, PR lookup) see the
/// branch a child session created even when the node itself never recorded it.
///
/// `Ok(None)` when the session carries no stack (an ordinary, non-orchestrator session).
pub fn read_stack_with_resolved_branches(
    fs: Arc<dyn Fs>,
    sessions_root: &Path,
    orchestrator_session_id: &str,
) -> Result<Option<WorkQueue>, WorkflowError> {
    let dir =
        crate::session_lifecycle::unified_session_dir_path(sessions_root, orchestrator_session_id);
    let Some(mut stack) = read_session_stack(Arc::clone(&fs), &dir)? else {
        return Ok(None);
    };
    for node in &mut stack.nodes {
        node.branch = resolve_stack_node_branch(&*fs, sessions_root, node);
    }
    Ok(Some(stack))
}

/// Sync a stack node's child_state + pr_status from the child session's changeset.
/// Reads child via `unified_session_dir_path(sessions_root, node.session_id)` + `read_changeset`.
pub fn sync_stack_node_from_child(
    fs: Arc<dyn Fs>,
    orchestrator_session_dir: &Path,
    sessions_root: &Path,
    node_id: &str,
) -> Result<(), WorkflowError> {
    // Resolve the child session id from the current orchestrator stack before any write.
    let session_id = read_session_stack(Arc::clone(&fs), orchestrator_session_dir)?
        .as_ref()
        .and_then(|s| s.node(node_id))
        .and_then(|n| n.session_id.clone());
    let Some(session_id) = session_id else {
        return Ok(());
    };

    let child_dir = crate::session_lifecycle::unified_session_dir_path(sessions_root, &session_id);
    let child = read_changeset_on(&*fs, &child_dir)?;
    let child_state = child.state.current.clone();
    let pr_status = child
        .workflow
        .as_ref()
        .and_then(|w| w.github_pr_status.clone());

    update_stack_atomic(fs, orchestrator_session_dir, |stack| {
        if let Some(node) = stack.nodes.iter_mut().find(|n| n.node_id == node_id) {
            node.child_state = Some(child_state);
            node.pr_status = pr_status;
        }
    })
}

#[cfg(test)]
mod stack_tests;
