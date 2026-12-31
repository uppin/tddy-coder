//! Assembling node views: a queue's items read with their child session states and live PR states.

use std::path::Path;

use tddy_changeset_api::api::changeset::WorkQueue;
use tddy_changeset_api::api::store::WorkQueueGraph;
use tddy_fs_contract::Fs;
use tddy_session_store_api::api::error::WorkflowError;

use tddy_github_api::api::pr_api::GithubPrApi;
use tddy_work_queue_rules::node_views::{ChildPhase, NodeView, PrLiveStatus};

/// Assemble NodeView list from orchestrator changeset + child changesets + live GitHub.
pub fn assemble_views(
    fs: &dyn Fs,
    parent_dir: &Path,
    sessions_root: &Path,
    stack: &WorkQueue,
    gh: &dyn GithubPrApi,
    _default_branch: &str,
) -> Result<Vec<NodeView>, WorkflowError> {
    assemble_views_with(fs, parent_dir, sessions_root, stack, |branch| {
        Ok(gh
            .get_open_pr(branch)?
            .map(|pr| (pr.number, pr.base_branch)))
    })
}

/// [`assemble_views`] with the open-PR lookup supplied: `open_pr_of(branch)` answers the open PR's
/// `(number, base branch)` for a node's resolved branch, `None` when it has none. The lookup is the
/// only part that reads GitHub, so a caller that reads through the inbox answers it from rows it has
/// already fetched (see `inbox_reads`).
pub(crate) fn assemble_views_with(
    fs: &dyn Fs,
    parent_dir: &Path,
    sessions_root: &Path,
    stack: &WorkQueue,
    mut open_pr_of: impl FnMut(&str) -> Result<Option<(u64, String)>, WorkflowError>,
) -> Result<Vec<NodeView>, WorkflowError> {
    use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
    use tddy_changeset_api::api::store::{read_changeset_on, resolve_stack_node_branch};

    let order = stack.topo_order()?;

    let mut views: Vec<NodeView> = Vec::with_capacity(stack.nodes.len());

    for node_id in &order {
        let node = stack
            .nodes
            .iter()
            .find(|n| &n.node_id == node_id)
            .expect("topo_order only contains node ids from the stack");

        // The branch a node stands on, hydrated from its child session when the node itself never
        // recorded one. Empty means "this node owns no branch yet" — never a fabricated name, which
        // would make the view claim a ref that does not exist.
        let branch = resolve_stack_node_branch(fs, sessions_root, node).unwrap_or_default();

        let (child_state, child_phase) = if let Some(ref session_id) = node.session_id {
            let child_dir = unified_session_dir_path(sessions_root, session_id);
            match read_changeset_on(fs, &child_dir) {
                Ok(cs) => {
                    let state = cs.state.current.clone();
                    let phase = workflow_state_to_child_phase(&state);
                    (Some(state), phase)
                }
                Err(_) => (None, ChildPhase::Building),
            }
        } else {
            let spawn_request_marker = parent_dir
                .join(".workflow")
                .join(format!("spawn-request-{node_id}.json"));
            if spawn_request_marker.exists() {
                (None, ChildPhase::SpawnRequested)
            } else {
                (None, ChildPhase::NotSpawned)
            }
        };

        // A PR belongs to the branch, not to the child session that happened to create it: report
        // it for every node that owns a branch, whether or not a session is still attached.
        let pr = if !branch.is_empty() {
            match open_pr_of(&branch)? {
                Some((number, base)) => PrLiveStatus::Open { number, base },
                None => {
                    if let Some(ref status) = node.pr_status {
                        match status.phase.as_str() {
                            "merged" => PrLiveStatus::Merged,
                            "closed" => PrLiveStatus::Closed,
                            _ => PrLiveStatus::None,
                        }
                    } else {
                        PrLiveStatus::None
                    }
                }
            }
        } else {
            PrLiveStatus::None
        };

        views.push(NodeView {
            node_id: node_id.clone(),
            branch,
            parent_dep_ids: node.parents.clone(),
            child_session_id: node.session_id.clone(),
            child_state,
            child_phase,
            pr,
        });
    }

    Ok(views)
}

fn workflow_state_to_child_phase(state: &tddy_workflow::ids::WorkflowState) -> ChildPhase {
    match state.as_str() {
        "Done" | "End" => ChildPhase::ReadyForPr,
        "Failed" | "Error" => ChildPhase::Failed(state.to_string()),
        _ => ChildPhase::Building,
    }
}

#[cfg(test)]
mod tests;
