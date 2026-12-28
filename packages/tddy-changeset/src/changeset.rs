//! The `changeset.yaml` manifest and the work queue it can carry.
//!
//! The manifest's values and the work-queue records are the format library's
//! (`tddy_changeset_format::changeset`), re-exported here where the module has always lived; the
//! reads and writes through the filesystem port ([`io`]), the merge into the graph context
//! ([`merge`]) and the stack a session owns on disk ([`session_stack`]) are this crate's.

pub use tddy_changeset_format::changeset::{model, work_queue};

mod io;
mod merge;
mod session_stack;

pub use io::*;
pub use merge::*;
pub use model::*;
pub use session_stack::{
    link_work_item_to_session, read_session_stack, read_stack_with_resolved_branches,
    resolve_stack_node_branch, sync_stack_node_from_child, update_stack_atomic,
};
pub use work_queue::*;

use crate::error::WorkflowError;

/// The work-queue graph decisions the implementation owns: the topological order and the base
/// ref a child worktree branches off. They report the workflow error, which the format library
/// — a library — may not name, so they are trait methods here rather than methods of
/// [`work_queue::WorkQueue`], and every caller names this trait once.
pub trait WorkQueueGraph {
    /// Kahn topological sort over node_id/parents relationships.
    /// Returns ordered list of node_ids (leaves last). Cycle → WorkflowError::ChangesetInvalid.
    fn topo_order(&self) -> Result<Vec<String>, WorkflowError>;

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
    fn base_ref_for_spawn(
        &self,
        node_id: &str,
        stack_bottom_base: &str,
    ) -> Result<String, WorkflowError>;
}

impl WorkQueueGraph for work_queue::WorkQueue {
    fn topo_order(&self) -> Result<Vec<String>, WorkflowError> {
        let (order, complete) = self.topo_order_partial();
        if complete {
            Ok(order)
        } else {
            Err(WorkflowError::ChangesetInvalid(format!(
                "cycle detected in PR-stack DAG: only {} of {} nodes orderable",
                order.len(),
                self.nodes.len()
            )))
        }
    }

    fn base_ref_for_spawn(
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

#[cfg(test)]
mod stack_tests;
