//! A work queue's lineage read through the GitHub inbox (`#workqueue` 9/14). The edges themselves and
//! the rules over them are `tddy_work_queue_rules::lineage`.

use tddy_changeset_api::api::changeset::WorkQueue;
use tddy_github_api::api::pr_api::PrState;
use tddy_github_inbox_api::api::{GithubInboxReads, RepoSlug};
use tddy_work_queue_rules::lineage::{
    dependencies_of, line_endpoint_of_base, planned_line_parent, LineEndpoint, QueueGraph,
};

/// Every item's line endpoint: its PR's base read through the inbox, else its planned base.
///
/// An item whose planned base names an unknown item is left out (there is no endpoint to draw).
pub async fn line_edges_through_inbox(
    inbox: &dyn GithubInboxReads,
    repo: &RepoSlug,
    queue: &WorkQueue,
    trunk: &str,
) -> Vec<(String, LineEndpoint)> {
    let mut edges = Vec::with_capacity(queue.nodes.len());
    for item in &queue.nodes {
        let from_pr = match item.branch.as_deref().filter(|b| !b.is_empty()) {
            Some(branch) => match inbox.pr_for_head(repo, branch).await {
                Ok(cached) => cached
                    .value
                    .filter(|pr| matches!(pr.state, PrState::Open | PrState::Draft))
                    .map(|pr| line_endpoint_of_base(queue, &pr.base_branch, trunk)),
                // An unread PR is not "no PR": the planned base stands until the inbox answers.
                Err(error) => {
                    log::debug!("lineage: PR of {branch} unreadable: {error:?}");
                    None
                }
            },
            None => None,
        };
        let endpoint = from_pr.or_else(|| planned_line_parent(queue, &item.node_id, trunk).ok());
        if let Some(endpoint) = endpoint {
            edges.push((item.node_id.clone(), endpoint));
        }
    }
    edges
}

/// The queue's lineage: line edges through the inbox, dependency edges as stored.
pub async fn queue_graph(
    inbox: &dyn GithubInboxReads,
    repo: &RepoSlug,
    queue: &WorkQueue,
    trunk: &str,
) -> QueueGraph {
    QueueGraph {
        line: line_edges_through_inbox(inbox, repo, queue, trunk).await,
        dependencies: dependencies_of(queue),
    }
}
