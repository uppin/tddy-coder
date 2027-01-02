//! A work queue's trunk, read through the host's GitHub inbox (`#queue-truth` 12/12): the tip of
//! the project's trunk, the checks at it, and which items' pull requests GitHub says are behind
//! it. The trunk watch's own project resolution is reused, so the queue reads the branch the
//! orchestrator is told the commits of.
//!
//! Nothing here polls: the queue asks when a trunk commit or the tip's checks are announced. The
//! inbox answers from its cached rows, revalidated by ETag.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::{TrunkChecks, WorkQueue};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_github_api::api::pr_api::CheckRun;
use tddy_github_api::api::trunk_feed::{Conditional, RepoSlug, TrunkFeed};
use tddy_github_inbox_api::api::GithubInboxReads;
use tddy_session_activity::pr_activity::ChecksState;
use tddy_session_activity::trunk_watch::TrunkSubscription;
use tddy_work_queue_api::api::state_sync::{TrunkReading, TrunkReadings};
use tddy_work_queue_rules::pr_changes::repo_of_pr_url;
use tddy_work_queue_rules::trunk_state::has_open_pr;

use super::super::svc_pr_watch_wiring::checks_state_of;
use super::{repo_of_project, DaemonSessionHost, HostTrunkSource};

/// What GitHub calls a pull request whose head lacks commits of its base.
const BEHIND: &str = "behind";

impl HostTrunkSource {
    /// `project_id`'s project row, its repository and its trunk ref (`origin/master`), for the
    /// session `session_id` of `os_user`.
    pub(super) fn trunk_of(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
    ) -> Result<
        (
            tddy_projects::project_storage::ProjectData,
            RepoSlug,
            String,
        ),
        String,
    > {
        let row = self
            .host
            .project_row(os_user, session_id, project_id)
            .ok_or_else(|| "the project's row cannot be read".to_string())?;
        let repo = repo_of_project(&row)?;
        let projects_dir = tddy_daemon_kernel::user_paths::projects_path_for_user(
            os_user,
            Some(self.host.tddy_data_dir()),
        )
        .ok_or_else(|| "could not resolve the projects path".to_string())?;
        let git = (self.host.git())().map_err(|e| e.to_string())?;
        let trunk_ref = tddy_projects::project_storage::effective_integration_base_ref_for_project(
            &git,
            &*self.plumbing,
            &*self.host.fs,
            &projects_dir,
            project_id,
        )
        .map_err(|e| e.to_string())?;
        Ok((row, repo, trunk_ref))
    }
}

/// The branch a trunk ref names: `master` for `origin/master`.
pub(super) fn branch_of(trunk_ref: &str) -> String {
    trunk_ref
        .split_once('/')
        .map_or(trunk_ref, |(_, branch)| branch)
        .to_string()
}

/// [`TrunkReadings`] over the host's inbox, for one OS user's queues.
struct HostTrunkReadings {
    source: Arc<HostTrunkSource>,
    queues: SessionWorkQueues,
    os_user: String,
    /// The signed-in person the daemon maps the OS user to, whose account reads a project that
    /// does not use the host's `gh`.
    github_subject: Option<String>,
}

#[async_trait]
impl TrunkReadings for HostTrunkReadings {
    async fn read_trunk(&self, queue_owner_session_id: &str) -> Result<TrunkReading, String> {
        let record = self
            .queues
            .read(queue_owner_session_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("session {queue_owner_session_id} owns no work queue here"))?;
        let (source, os_user) = (Arc::clone(&self.source), self.os_user.clone());
        let (owner, project) = (
            queue_owner_session_id.to_string(),
            record.project_id.clone(),
        );
        let (row, repo, trunk_ref) =
            tokio::task::spawn_blocking(move || source.trunk_of(&os_user, &owner, &project))
                .await
                .map_err(|error| error.to_string())??;
        let branch = branch_of(&trunk_ref);
        // The repository is read with the project's own account, registered here: a read at the
        // daemon's start does not wait for an orchestrator to subscribe.
        let feed = self.source.feed_for(
            &row,
            &TrunkSubscription {
                project_id: record.project_id.clone(),
                os_user: self.os_user.clone(),
                session_id: queue_owner_session_id.to_string(),
                github_subject: self.github_subject.clone(),
            },
            &repo,
        )?;
        let commits = match feed
            .newest_commits(&repo, &branch, None)
            .await
            .map_err(|error| error.0)?
        {
            Conditional::Modified { value, .. } => value,
            Conditional::NotModified { .. } => {
                return Err("the trunk's commits answered not-modified to a plain read".into())
            }
        };
        let tip_sha = commits
            .first()
            .map(|commit| commit.sha.clone())
            .ok_or_else(|| format!("{branch} has no commits"))?;
        let inbox: Arc<dyn GithubInboxReads> = self.source.inbox.clone();
        let runs = inbox
            .checks_at(&repo, &tip_sha)
            .await
            .map_err(|error| format!("the checks at {tip_sha}: {error:?}"))?
            .value;
        Ok(TrunkReading {
            branch,
            tip_sha,
            checks: trunk_checks_of(&runs),
            behind: behind_items(&*inbox, &repo, &record.queue).await?,
        })
    }
}

/// The trunk's checks as the queue keeps them. A tip with no runs yet is still running: a fresh
/// commit has none for its first seconds, and reading that as green would let a merge through
/// before its checks began. The checks event for the tip reads it again.
fn trunk_checks_of(runs: &[CheckRun]) -> TrunkChecks {
    match checks_state_of(runs) {
        None | Some(ChecksState::Pending) => TrunkChecks::Running,
        Some(ChecksState::Passed) => TrunkChecks::Green,
        Some(ChecksState::Failed { failing }) => TrunkChecks::Red { failing },
    }
}

/// The items of `queue` whose open pull request on `repo` GitHub reports behind its base.
async fn behind_items(
    inbox: &dyn GithubInboxReads,
    repo: &RepoSlug,
    queue: &WorkQueue,
) -> Result<BTreeSet<String>, String> {
    let named = format!("{}/{}", repo.owner, repo.name);
    let mut behind = BTreeSet::new();
    for item in queue.nodes.iter().filter(|item| has_open_pr(item)) {
        let Some(pr) = item.pr.as_ref() else {
            continue;
        };
        if repo_of_pr_url(&pr.url).as_deref() != Some(named.as_str()) {
            continue;
        }
        let detail = inbox
            .pr(repo, pr.number)
            .await
            .map_err(|error| format!("pull request #{}: {error:?}", pr.number))?
            .value;
        if detail.mergeable_state == BEHIND {
            behind.insert(item.node_id.clone());
        }
    }
    Ok(behind)
}

impl DaemonSessionHost {
    /// The queue's [`TrunkReadings`] over the host's GitHub inbox, for `os_user`'s `queues` (read as
    /// `github_subject`'s account where a project uses one); `None` on a host with no inbox.
    pub fn queue_trunk_readings(
        &self,
        os_user: &str,
        github_subject: Option<String>,
        queues: SessionWorkQueues,
    ) -> Option<Arc<dyn TrunkReadings>> {
        let watching = self.installs.trunk_watching.as_ref()?;
        Some(Arc::new(HostTrunkReadings {
            source: Arc::clone(&watching.source),
            queues,
            os_user: os_user.to_string(),
            github_subject,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_github_api::api::pr_api::CheckStatus;

    fn a_run(name: &str, status: CheckStatus, conclusion: &str) -> CheckRun {
        CheckRun {
            name: name.to_string(),
            status,
            conclusion: conclusion.to_string(),
            ..CheckRun::default()
        }
    }

    #[test]
    fn a_tip_with_failed_runs_is_red_naming_them_and_one_with_running_runs_is_running() {
        let failed = [
            a_run("Rust tests", CheckStatus::Completed, "failure"),
            a_run("Rust lint", CheckStatus::Completed, "success"),
        ];
        let running = [a_run("Rust tests", CheckStatus::InProgress, "")];

        assert_eq!(
            (trunk_checks_of(&failed), trunk_checks_of(&running)),
            (
                TrunkChecks::Red {
                    failing: vec!["Rust tests".to_string()]
                },
                TrunkChecks::Running
            )
        );
    }

    #[test]
    fn a_tip_with_passing_runs_is_green_and_one_with_no_runs_yet_is_still_running() {
        let passed = [a_run("Rust tests", CheckStatus::Completed, "success")];

        assert_eq!(
            (trunk_checks_of(&passed), trunk_checks_of(&[])),
            (TrunkChecks::Green, TrunkChecks::Running)
        );
    }

    #[test]
    fn a_trunk_ref_names_its_branch() {
        assert_eq!(
            (branch_of("origin/master"), branch_of("master")),
            ("master".to_string(), "master".to_string())
        );
    }
}
