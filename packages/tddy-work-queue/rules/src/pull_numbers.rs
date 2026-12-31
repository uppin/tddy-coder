//! Which pull request a stack node is.

use tddy_changeset_format::changeset::{GithubPrStatus, WorkQueue};

/// Extract the PR number from a GitHub PR URL stored in `GithubPrStatus`.
/// Parses `.../pull/{number}` from the URL.
///
/// This is the system's single mechanism for "which pull request is this node": `WorkItem` carries
/// no PR-number field, so every caller that needs one recovers it from the recorded URL. Public so
/// the PR-inspection reads resolve a node the same way the merge and repoint paths already do —
/// a second, differently-derived answer would be a second source of truth.
pub fn pr_number_from_status_url(status: Option<&GithubPrStatus>) -> Option<u64> {
    let url = status?.url.as_deref()?;
    url.rsplit('/').next()?.parse::<u64>().ok()
}

/// The pull number a stack node refers to: its assigned PR (`WorkItem.pr`, `#workqueue` 6/14) when it
/// has one, else the number recovered from the URL recorded in its `pr_status`.
///
/// The URL is the system's older "which PR is this node" mechanism (see
/// [`pr_number_from_status_url`]); a node that records neither is not addressable by `node_id` and
/// says so rather than guessing a number.
pub fn pull_number_for_node(stack: &WorkQueue, node_id: &str) -> Result<u64, String> {
    let node = stack
        .node(node_id)
        .ok_or_else(|| format!("pull_number_for_node: node '{node_id}' not found"))?;
    if let Some(assigned) = &node.pr {
        return Ok(assigned.number);
    }
    pr_number_from_status_url(node.pr_status.as_ref()).ok_or_else(|| {
        format!(
            "pull_number_for_node: node '{node_id}' records no pull request url, so it cannot be \
             addressed by node id — name the pull number instead"
        )
    })
}
