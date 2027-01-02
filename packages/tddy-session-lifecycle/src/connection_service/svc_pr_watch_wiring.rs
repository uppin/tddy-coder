//! The daemon's watch over the pull requests assigned to work items: the host's side of
//! [`tddy_session_activity::pr_activity::PrWatcher`].
//!
//! The watcher holds no loop and no clock: one task ([`DaemonSessionHost::spawn_trunk_watch`],
//! shared with the trunk watch) drives [`PrWatchWiring::step`], which keeps **one inbox
//! subscription per watched repository** — the inbox already reads each repository's events feed
//! centrally — drains the announcements it hands over, and maps each to the watched PR it
//! concerns. A PR nobody subscribes to is never read; a repository with no watched PR holds no
//! subscription, so the inbox stops its feed.
//!
//! The snapshot is built from the inbox's rows — the PR, the checks at its head, its conversation —
//! each revalidated by its own ETag, so an announcement re-reads only the rows that changed.
//!
//! A daemon restart loses the watcher's baselines (nothing is persisted): the first observation of
//! every PR is a fresh baseline that announces nothing, and no event is replayed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use tddy_github_api::api::pr_api::{CheckRun, CheckStatus, PrDetail};
use tddy_github_inbox_api::api::{
    EventKind, GithubInboxReads, InboxEvent, InboxSubscription, PrConversation, RepoSlug, RowKey,
};
use tddy_session_activity::api::pull_request_watch::PullRequestWatch;
use tddy_session_activity::pr_activity::{
    ChecksState, PrSnapshot, PrSnapshotSource, PrState, PrWatcher,
};
use tddy_session_activity_rules::pull_requests::PrRepo;

use super::DaemonSessionHost;

/// A PR's snapshot from the inbox's rows: the PR's lifecycle and draft flag, the checks at its
/// head, and its conversation. Pure, so the mapping is testable without an inbox.
pub(crate) fn pr_snapshot_from_rows(
    pr: &PrDetail,
    checks: &[CheckRun],
    conversation: &PrConversation,
) -> PrSnapshot {
    let (state, draft) = match pr.state {
        tddy_github_api::api::pr_api::PrState::Open => (PrState::Open, false),
        tddy_github_api::api::pr_api::PrState::Draft => (PrState::Open, true),
        tddy_github_api::api::pr_api::PrState::Merged => (PrState::Merged, false),
        tddy_github_api::api::pr_api::PrState::Closed => (PrState::Closed, false),
    };
    PrSnapshot {
        number: pr.number,
        title: pr.title.clone(),
        state,
        draft,
        head_sha: pr.head_sha.clone(),
        merge_sha: pr.merge_commit_sha.clone(),
        checks: checks_state_of(checks),
        reviews: conversation
            .reviews
            .iter()
            .filter(|review| {
                matches!(
                    review.state.as_str(),
                    "APPROVED" | "CHANGES_REQUESTED" | "COMMENTED"
                )
            })
            .map(|review| (review.author.clone(), review.state.clone()))
            .collect(),
        comment_count: (conversation.issue_comments.len() + conversation.review_comments.len())
            as u32,
    }
}

/// The settled verdict of `checks`: `None` when the head has no runs (yet), `Pending` while one is
/// queued or running, otherwise `Passed` when none failed and `Failed` naming those that did.
pub(super) fn checks_state_of(checks: &[CheckRun]) -> Option<ChecksState> {
    if checks.is_empty() {
        return None;
    }
    if checks
        .iter()
        .any(|run| run.status != CheckStatus::Completed)
    {
        return Some(ChecksState::Pending);
    }
    let failing: Vec<String> = checks
        .iter()
        .filter(|run| !matches!(run.conclusion.as_str(), "success" | "neutral" | "skipped"))
        .map(|run| run.name.clone())
        .collect();
    if failing.is_empty() {
        Some(ChecksState::Passed)
    } else {
        Some(ChecksState::Failed { failing })
    }
}

fn pr_repo(repo: &RepoSlug) -> PrRepo {
    PrRepo {
        owner: repo.owner.clone(),
        name: repo.name.clone(),
    }
}

/// The rows a PR's snapshot is built from — the PR, the checks at its head and its conversation —
/// each read through the inbox, which revalidates it by its own ETag.
pub(super) async fn read_pr_rows(
    inbox: &dyn GithubInboxReads,
    slug: &RepoSlug,
    number: u64,
) -> Result<(PrDetail, Vec<CheckRun>, PrConversation), String> {
    let pr = inbox
        .pr(slug, number)
        .await
        .map_err(|e| format!("{e:?}"))?
        .value;
    let checks = inbox
        .checks_at(slug, &pr.head_sha)
        .await
        .map_err(|e| format!("{e:?}"))?
        .value;
    let conversation = inbox
        .conversation(slug, number)
        .await
        .map_err(|e| format!("{e:?}"))?
        .value;
    Ok((pr, checks, conversation))
}

/// The inbox's rows as the watcher's snapshot source.
struct InboxPrSnapshots {
    inbox: Arc<dyn GithubInboxReads>,
}

#[async_trait]
impl PrSnapshotSource for InboxPrSnapshots {
    async fn snapshot(&self, repo: &PrRepo, number: u64) -> Result<PrSnapshot, String> {
        let slug = RepoSlug {
            owner: repo.owner.clone(),
            name: repo.name.clone(),
        };
        let (pr, checks, conversation) = read_pr_rows(&*self.inbox, &slug, number).await?;
        Ok(pr_snapshot_from_rows(&pr, &checks, &conversation))
    }
}

/// The host's PR watch: the watcher, and the one inbox subscription it holds per watched
/// repository.
pub(crate) struct PrWatchWiring {
    watcher: Arc<PrWatcher>,
    inbox: Arc<dyn GithubInboxReads>,
    subscriptions: Mutex<HashMap<RepoSlug, InboxSubscription>>,
}

impl PrWatchWiring {
    pub(crate) fn new(
        inbox: Arc<dyn GithubInboxReads>,
        liveness: Arc<dyn tddy_session_activity::pr_activity::SubscriberLiveness>,
        bus: Arc<crate::session_notifications::SessionNotificationBus>,
    ) -> Self {
        let watcher = Arc::new(PrWatcher::new(
            Arc::new(InboxPrSnapshots {
                inbox: Arc::clone(&inbox),
            }) as Arc<dyn PrSnapshotSource>,
            liveness,
            bus,
        ));
        Self {
            watcher,
            inbox,
            subscriptions: Mutex::new(HashMap::new()),
        }
    }

    /// The PR watcher the assignment hooks sync through.
    pub(crate) fn watcher(&self) -> Arc<PrWatcher> {
        Arc::clone(&self.watcher)
    }

    /// Keep one inbox subscription per watched repository, drain the announcements the inbox has
    /// handed over since the last step — mapping each to the watched PR it concerns — and sweep
    /// the watcher (stopped subscribers out, PRs settled for more than a day out).
    pub(crate) async fn step(&self, now_unix_ms: u64) {
        let watched = self.watcher.watched_repos();
        {
            let mut subscriptions = self.subscriptions.lock().unwrap_or_else(|e| e.into_inner());
            subscriptions.retain(|repo, _| {
                watched.contains(&PrRepo {
                    owner: repo.owner.clone(),
                    name: repo.name.clone(),
                })
            });
            for repo in &watched {
                let slug = RepoSlug {
                    owner: repo.owner.clone(),
                    name: repo.name.clone(),
                };
                subscriptions.entry(slug.clone()).or_insert_with(|| {
                    self.inbox.subscribe(
                        &slug,
                        &[EventKind::Pr, EventKind::Checks, EventKind::Comments],
                    )
                });
            }
        }

        // Drained under the lock, answered without it: `on_pr_changed` awaits.
        let announced: Vec<(RepoSlug, u64)> = {
            let mut subscriptions = self.subscriptions.lock().unwrap_or_else(|e| e.into_inner());
            let mut announced = Vec::new();
            for (repo, subscription) in subscriptions.iter_mut() {
                while let Some(event) = subscription.try_next() {
                    if let Some(number) = self.announced_pr(&event) {
                        announced.push((repo.clone(), number));
                    }
                }
            }
            announced
        };
        for (repo, number) in announced {
            self.watcher
                .on_pr_changed(&pr_repo(&repo), number, now_unix_ms)
                .await;
        }

        self.watcher.sweep(now_unix_ms);
    }

    /// The watched PR an inbox announcement concerns, or `None` when it concerns none: a PR row
    /// or a conversation row names its PR; a checks row names a head, matched against the heads
    /// last seen; a PR-for-head row is answered from the inbox's cache, never with a request.
    fn announced_pr(&self, event: &InboxEvent) -> Option<u64> {
        match &event.row {
            RowKey::Pr { number } | RowKey::Conversation { number } => Some(*number),
            RowKey::PrForHead { branch } => {
                let watched = self.watcher.watched_prs(&pr_repo(&event.repo));
                self.inbox
                    .peek_pr_for_head(&event.repo, branch)
                    .and_then(|cached| cached.value)
                    .filter(|pr| watched.iter().any(|(number, _)| *number == pr.number))
                    .map(|pr| pr.number)
            }
            RowKey::ChecksAt { sha } => self
                .watcher
                .watched_prs(&pr_repo(&event.repo))
                .into_iter()
                .find(|(_, head)| head == sha)
                .map(|(number, _)| number),
            RowKey::PrCommits { .. } | RowKey::BranchCommits { .. } | RowKey::Stack { .. } => None,
        }
    }
}

impl DaemonSessionHost {
    /// The PR watcher installed with [`super::DaemonSessionHost::with_trunk_watch`], or `None`
    /// on a host with none — what the `work_item_assign_pr` hooks sync through.
    pub fn pr_watcher(&self) -> Option<Arc<dyn PullRequestWatch>> {
        self.installs
            .trunk_watching
            .as_ref()
            .map(|watching| watching.pr_wiring.watcher() as Arc<dyn PullRequestWatch>)
    }
}

#[cfg(test)]
mod snapshot_mapping_tests {
    use super::*;
    use tddy_github_api::api::pr_api::{PrIssueComment, PrReview};

    fn an_open_pr() -> PrDetail {
        PrDetail {
            number: 42,
            url: "https://github.com/acme/app/pull/42".to_string(),
            title: "Add login".to_string(),
            body: String::new(),
            state: tddy_github_api::api::pr_api::PrState::Open,
            base_branch: "main".to_string(),
            head_branch: "feat/login".to_string(),
            head_sha: "aaaaaaa1111".to_string(),
            merge_commit_sha: None,
            mergeable: None,
            mergeable_state: "unknown".to_string(),
            additions: 0,
            deletions: 0,
            changed_files: 0,
        }
    }

    fn a_conversation(reviews: Vec<PrReview>) -> PrConversation {
        PrConversation {
            reviews,
            review_comments: vec![],
            issue_comments: vec![PrIssueComment {
                id: 1,
                author: "octocat".to_string(),
                body: "looks good".to_string(),
                created_at: "2026-11-30T10:00:00Z".to_string(),
            }],
        }
    }

    #[test]
    fn a_draft_pr_is_an_open_pr_marked_draft() {
        let draft = PrDetail {
            state: tddy_github_api::api::pr_api::PrState::Draft,
            ..an_open_pr()
        };

        let snapshot = pr_snapshot_from_rows(&draft, &[], &a_conversation(vec![]));

        assert_eq!(snapshot.state, PrState::Open);
        assert!(snapshot.draft);
        assert_eq!(snapshot.checks, None);
    }

    #[test]
    fn a_merged_pr_names_its_merge_commit_its_head() {
        let merged = PrDetail {
            state: tddy_github_api::api::pr_api::PrState::Merged,
            head_sha: "ccccccc3333".to_string(),
            merge_commit_sha: Some("ddddddd4444".to_string()),
            ..an_open_pr()
        };

        let snapshot = pr_snapshot_from_rows(&merged, &[], &a_conversation(vec![]));

        assert_eq!(snapshot.state, PrState::Merged);
        assert_eq!(snapshot.merge_sha.as_deref(), Some("ddddddd4444"));
    }

    #[test]
    fn the_checks_settle_only_when_every_run_has() {
        let runs = vec![
            CheckRun {
                id: 1,
                name: "lint".to_string(),
                status: CheckStatus::Completed,
                conclusion: "success".to_string(),
                started_at: None,
                completed_at: None,
                details_url: String::new(),
            },
            CheckRun {
                id: 2,
                name: "test".to_string(),
                status: CheckStatus::Completed,
                conclusion: "failure".to_string(),
                started_at: None,
                completed_at: None,
                details_url: String::new(),
            },
        ];

        let snapshot = pr_snapshot_from_rows(&an_open_pr(), &runs, &a_conversation(vec![]));

        assert_eq!(
            snapshot.checks,
            Some(ChecksState::Failed {
                failing: vec!["test".to_string()]
            })
        );
    }

    #[test]
    fn a_dismissed_review_is_not_a_submitted_review() {
        let conversation = a_conversation(vec![
            PrReview {
                id: 1,
                author: "hubot".to_string(),
                state: "DISMISSED".to_string(),
                body: String::new(),
                submitted_at: "2026-11-30T09:00:00Z".to_string(),
            },
            PrReview {
                id: 2,
                author: "octocat".to_string(),
                state: "APPROVED".to_string(),
                body: String::new(),
                submitted_at: "2026-11-30T10:00:00Z".to_string(),
            },
        ]);

        let snapshot = pr_snapshot_from_rows(&an_open_pr(), &[], &conversation);

        assert_eq!(
            snapshot.reviews,
            vec![("octocat".to_string(), "APPROVED".to_string())]
        );
    }
}
