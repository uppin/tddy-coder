//! Node views: a queue's items with their child session states and live PR states, and the
//! effective base ref each one is rebased onto.

use tddy_workflow::ids::WorkflowState;

/// Coarse phase of a single child PR node as seen by the orchestrator.
#[derive(Debug, Clone, PartialEq)]
pub enum ChildPhase {
    NotSpawned,
    SpawnRequested,
    Building,
    ReadyForPr,
    PrOpen,
    Failed(String),
}

/// Live GitHub PR status for one stack node branch.
#[derive(Debug, Clone, PartialEq)]
pub enum PrLiveStatus {
    None,
    Open { number: u64, base: String },
    Queued,
    Merged,
    Closed,
}

/// Snapshot of one stack node as seen during an assess tick.
#[derive(Debug, Clone)]
pub struct NodeView {
    pub node_id: String,
    pub branch: String,
    pub parent_dep_ids: Vec<String>,
    pub child_session_id: Option<String>,
    pub child_state: Option<WorkflowState>,
    pub child_phase: ChildPhase,
    pub pr: PrLiveStatus,
}

/// Effective base ref for a node (skips merged ancestors; returns default_branch when all merged).
pub fn effective_base_ref(node_id: &str, views: &[NodeView], default_branch: &str) -> String {
    let Some(node) = views.iter().find(|v| v.node_id == node_id) else {
        return default_branch.to_string();
    };
    if node.parent_dep_ids.is_empty() {
        return default_branch.to_string();
    }
    // Walk each parent; if all are merged, collapse to default_branch.
    // Otherwise return the branch of the nearest unmerged parent. A parent whose branch is not
    // known yet names no ref, so it is skipped exactly like an absent one — same rule as
    // `WorkQueue::effective_base_refs`.
    for parent_id in &node.parent_dep_ids {
        let Some(parent_view) = views.iter().find(|v| &v.node_id == parent_id) else {
            continue;
        };
        if parent_view.branch.is_empty() {
            continue;
        }
        if !matches!(parent_view.pr, PrLiveStatus::Merged) {
            return parent_view.branch.clone();
        }
    }
    // All parents are merged → use default_branch
    default_branch.to_string()
}

#[cfg(test)]
mod tests;
