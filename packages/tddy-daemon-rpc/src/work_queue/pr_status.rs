//! The PR leg of a branch resolution, and the base-sync leg beside it, read with the calling
//! operator's own GitHub credential.

use super::branch_legs::{base_sync_through_cache, base_sync_unavailable, base_sync_view};
use super::warn_gate::WarnGate;
use super::WorkQueueRpcHandler;

impl WorkQueueRpcHandler {
    /// The inbox and repository `target`'s PR reads go through, with the project's credential
    /// registered for the repository (`#workqueue` 6/14). `Err` carries the operator-facing reason the
    /// reads cannot be made — no project, no GitHub remote, no usable account, no inbox on this
    /// daemon — which [`Self::pr_status_for_caller`] reports as *unavailable*.
    pub(crate) fn pr_site_for_target(
        &self,
        os_user: &str,
        session_token: &str,
        sessions_base: &std::path::Path,
        target: &super::project_stacks::WorkQueueTarget,
    ) -> Result<tddy_worktree_service_api::api::session_pull_requests::PullRequestSite, String>
    {
        use super::project_stacks::WorkQueueTarget;
        let (session_id, project_id) = match target {
            WorkQueueTarget::Address(address) => {
                (address.queue_id.clone(), address.project_id.clone())
            }
            WorkQueueTarget::Session(session_id) => {
                let session_dir = self
                    .session_dir_for_target(sessions_base, target)
                    .map_err(|status| status.message().to_string())?;
                let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
                    self.fs.as_ref(),
                    &session_dir,
                )
                .map_err(|e| format!("the session's project cannot be read: {e}"))?;
                (session_id.clone(), metadata.project_id)
            }
        };
        self.pull_requests
            .site_for_session(os_user, &session_id, &project_id, session_token)
            .map_err(|status| status.message().to_string())
    }

    /// PR status for one branch, read through the daemon's GitHub inbox as the project's account —
    /// a second reader of the same branch costs no GitHub request.
    ///
    /// `repo_root` is `None` when no file in the session directory records a checkout (see
    /// [`tddy_changeset_api::api::session_metadata::repo_root_for_session`]) — an unknown repository, not a repository without PRs.
    /// `site` is [`Self::pr_site_for_target`]'s answer.
    ///
    /// Never fails: a lookup that cannot be performed degrades this one field to *unavailable* (D8),
    /// and stub/demo authentication resolves to an empty result (D12) — so the enclosing RPC keeps
    /// returning its other legs instead of collapsing into an error the web discards wholesale.
    pub(crate) async fn pr_status_for_caller(
        &self,
        site: Result<
            tddy_worktree_service_api::api::session_pull_requests::PullRequestSite,
            String,
        >,
        repo_root: Option<&std::path::Path>,
        branch: &str,
    ) -> tddy_service_interface::proto::work_queue::PrStatusView {
        use tddy_service_interface::proto::work_queue::PrStatusView;

        // A missing checkout leaves the lookup un-performable, so it is *unavailable* with a reason —
        // reporting `exists = false` would claim the branch has no PR when in fact nothing was ever
        // asked (D8).
        let view = if repo_root.is_none() {
            pr_status_unavailable(
                branch,
                "no checkout is recorded for this session, so its GitHub repository is unknown"
                    .to_string(),
            )
        } else {
            // A demo never reaches GitHub, so stub mode answers first whatever the project's account
            // says.
            let stub_mode = self
                .config
                .github
                .as_ref()
                .and_then(|g| g.stub)
                .unwrap_or(false);
            if stub_mode {
                PrStatusView::default()
            } else {
                match site {
                    Ok(site) => match self.work_queue_engine.get() {
                        Ok(engine) => {
                            engine
                                .pr_status_view_through_inbox(
                                    site.inbox.as_ref(),
                                    &site.repo,
                                    branch,
                                )
                                .await
                        }
                        Err(reason) => pr_status_unavailable(branch, reason),
                    },
                    Err(reason) => pr_status_unavailable(branch, reason),
                }
            }
        };
        // An *available* view means the branch's condition is gone: its next failure warns again.
        if !view.unavailable {
            WarnGate::shared().clear(branch);
        }
        view
    }

    /// How the branch stands against the base the caller named, for `QueryBranch`'s fifth leg.
    ///
    /// Never fails, exactly like the session, worktree, remote and PR legs beside it: an unnamed
    /// base, an unknown checkout, a probe that could not run and a probe that ran out of time all
    /// arrive as `unavailable` carrying a reason. A comparison that could not be made is byte-
    /// identical to a healthy one on every other field, so the discriminator is the only thing that
    /// keeps "could not tell" from rendering as "clean" (PRD D27).
    ///
    /// An unnamed base is reported unavailable rather than substituted with the project default
    /// (D29): this is a display, and the number beside a row must describe the same base the row's
    /// own base line shows.
    pub(crate) async fn base_sync_leg(
        &self,
        repo_root: Option<&std::path::Path>,
        branch: &str,
        base_branch: &str,
    ) -> Option<tddy_service_interface::proto::work_queue::BranchBaseSync> {
        if base_branch.is_empty() {
            return Some(base_sync_unavailable(
                "",
                "no base branch was named for this branch, so there is nothing to compare it \
                 against",
            ));
        }
        let Some(repo_root) = repo_root else {
            return Some(base_sync_unavailable(
                base_branch,
                "no checkout is recorded for this session, so its repository could not be resolved",
            ));
        };

        let probe_root = repo_root.to_path_buf();
        let probe_branch = branch.to_string();
        let probe_base = base_branch.to_string();
        let git = std::sync::Arc::clone(&self.git);
        let worktrees = std::sync::Arc::clone(&self.session_worktrees);
        let host_git = match crate::installed_host_git(&self.host_git) {
            Ok(host_git) => host_git,
            Err(refusal) => {
                return Some(base_sync_unavailable(base_branch, refusal.message()));
            }
        };
        let probed = self
            .query_branch_lanes
            .base_sync
            .run(
                format!("{}|{branch}|{base_branch}", repo_root.display()),
                self.config.spawn_worker_request_timeout(),
                "QueryBranch: compare branch against base",
                move || {
                    Ok(base_sync_through_cache(
                        &*worktrees,
                        &git,
                        &*host_git,
                        &probe_root,
                        &probe_branch,
                        &probe_base,
                    ))
                },
            )
            .await;

        Some(match probed {
            Ok(Ok(sync)) => base_sync_view(sync),
            Ok(Err(reason)) => base_sync_unavailable(base_branch, &reason),
            // A timeout degrades this leg; it must not take the other four with it.
            Err(status) => base_sync_unavailable(
                base_branch,
                &format!("the comparison did not complete: {}", status.message()),
            ),
        })
    }
}

/// Derive `owner/repo` from a repo's `origin` remote URL, for GitHub API namespacing.
/// Returns `None` when the remote can't be read or isn't a recognizable GitHub URL.
pub(crate) fn owner_repo_from_repo_root(
    git: &tddy_git_exec_contract::GitResolver,
    repo_root: &std::path::Path,
) -> Option<String> {
    let out = git()
        .and_then(|git| {
            git.command()
                .current_dir(repo_root)
                .args(["remote", "get-url", "origin"])
                .output()
        })
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let remote_url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    tddy_github_api::api::pr_api::owner_repo_from_remote_url(&remote_url)
}

/// A PR status the daemon could not look up: *unavailable* with an operator-facing `reason`, never
/// `exists = false` (D8). Logged through the process-wide [`WarnGate`] — a branch is polled every few
/// seconds, so the same line would otherwise repeat ~2,200 times an hour (81 MB of daemon log); a
/// changed reason warns again, and a lookup that succeeds clears the branch's key.
fn pr_status_unavailable(
    branch: &str,
    reason: String,
) -> tddy_service_interface::proto::work_queue::PrStatusView {
    if WarnGate::shared().should_warn(branch, &reason) {
        log::warn!("PR status unavailable for branch {branch}: {reason}");
    }
    tddy_service_interface::proto::work_queue::PrStatusView {
        unavailable: true,
        unavailable_reason: reason,
        ..Default::default()
    }
}
