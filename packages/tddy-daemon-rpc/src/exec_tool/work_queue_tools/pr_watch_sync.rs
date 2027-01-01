//! The PR-watch sync a work-queue edit triggers: after an edit changed which pull requests the
//! queue's items carry, the queue owner's subscriptions are made to match them.

use std::collections::{HashMap, HashSet};

use super::OpEnv;
use crate::exec_tool::work_queue_tools::stack_tools::DaemonStackTools;

impl DaemonStackTools {
    /// After an edit changed which PRs the queue's items carry, make the queue owner's PR
    /// subscriptions match them: every PR now assigned subscribed (its baseline read; a PR whose
    /// baseline cannot be read is logged and retried at the next edit), every PR no longer
    /// assigned unsubscribed. Best effort — the queue itself is the source of truth, so a failure
    /// here changes no answer.
    pub(super) async fn sync_queue_pr_watches(&self, env: &OpEnv) {
        use tddy_session_activity_rules::pull_requests::PrRepo;

        let Some(watcher) = &self.pr_watcher else {
            log::debug!("this host watches no pull requests: the queue's edit syncs none");
            return;
        };
        let Some(owner) = &env.queue_id else {
            return;
        };
        let Ok(stack) = env.stack() else {
            return;
        };
        // The PRs still assigned, grouped by the repository each is on, as its URL names it.
        let mut assigned: HashMap<PrRepo, Vec<u64>> = HashMap::new();
        for node in &stack.nodes {
            let Some(pr) = &node.pr else {
                continue;
            };
            if let Some(repo) = pr_repo_of_url(&pr.url) {
                assigned.entry(repo).or_default().push(pr.number);
            }
        }
        // Every repository the owner still subscribes to is synced too, so one that lost its
        // last assigned PR is unsubscribed from it.
        let repos: HashSet<PrRepo> = assigned
            .keys()
            .cloned()
            .chain(
                watcher
                    .subscriptions_of(owner)
                    .into_iter()
                    .map(|(repo, _)| repo),
            )
            .collect();
        for repo in repos {
            let numbers = assigned.get(&repo).cloned().unwrap_or_default();
            watcher
                .sync_session(&self.os_user, &env.project_id, owner, &repo, &numbers)
                .await;
        }
    }
}

/// The repository a pull request's URL (`https://<host>/<owner>/<name>/pull/<n>`) names.
pub(crate) fn pr_repo_of_url(
    url: &str,
) -> Option<tddy_session_activity_rules::pull_requests::PrRepo> {
    let after_scheme = url.split_once("://")?.1;
    let mut segments = after_scheme.split('/');
    let _host = segments.next()?;
    let owner = segments.next()?;
    let name = segments.next()?;
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    Some(tddy_session_activity_rules::pull_requests::PrRepo {
        owner: owner.to_string(),
        name: name.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_request_url_names_its_repository() {
        let repo = pr_repo_of_url("https://github.com/acme/app/pull/42").expect("parsed");

        assert_eq!(repo.owner, "acme");
        assert_eq!(repo.name, "app");
    }

    #[test]
    fn a_url_without_a_repository_names_none() {
        assert_eq!(pr_repo_of_url("https://github.com/"), None);
    }
}
