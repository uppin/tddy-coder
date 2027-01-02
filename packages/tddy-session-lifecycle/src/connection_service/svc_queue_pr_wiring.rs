//! What the queue's PR sync reads a pull request with (`#queue-truth` 7/12): the host's GitHub
//! inbox, its rows folded into the snapshot the queue writes on an item.
//!
//! The sync itself lives in `tddy-work-queue` and is composed by the daemon; the host owns the
//! inbox, so it hands the daemon the two things that need it: the inbox to subscribe to, and the
//! [`PrSnapshots`] port over it.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_github_api::api::pr_api::{CheckRun, PrDetail, PrState as GithubPrState};
use tddy_github_inbox_api::api::{GithubInboxReads, PrConversation, RepoSlug};
use tddy_session_activity::pr_activity::ChecksState;
use tddy_work_queue_api::api::state_sync::PrSnapshots;
use tddy_work_queue_rules::pr_changes::{PrChecks, PrSnapshot, PrState};

use super::svc_pr_watch_wiring::{checks_state_of, read_pr_rows};
use super::DaemonSessionHost;

/// A PR as the queue shows it on its item, from the inbox's rows: its lifecycle, the checks at its
/// head, the review decision its conversation settles on, and whether it can merge. Pure, so the
/// mapping is testable without an inbox.
pub(crate) fn queue_pr_snapshot(
    pr: &PrDetail,
    checks: &[CheckRun],
    conversation: &PrConversation,
) -> PrSnapshot {
    PrSnapshot {
        number: pr.number,
        state: match pr.state {
            GithubPrState::Open => PrState::Open,
            GithubPrState::Draft => PrState::Draft,
            GithubPrState::Merged => PrState::Merged,
            GithubPrState::Closed => PrState::Closed,
        },
        head_sha: pr.head_sha.clone(),
        checks: match checks_state_of(checks) {
            None => PrChecks::None,
            Some(ChecksState::Pending) => PrChecks::Running,
            Some(ChecksState::Passed) => PrChecks::Passed,
            Some(ChecksState::Failed { failing }) => PrChecks::Failed { names: failing },
        },
        review: review_decision(conversation),
        mergeable: pr.mergeable,
    }
}

/// GitHub's review decision as the reviews give it: each reviewer's latest verdict counts (a plain
/// comment changes none, a dismissal withdraws one); one asking for changes outweighs approvals.
fn review_decision(conversation: &PrConversation) -> Option<String> {
    let mut verdicts: Vec<(&str, &str)> = Vec::new();
    for review in &conversation.reviews {
        let state = review.state.as_str();
        if !matches!(state, "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED") {
            continue;
        }
        verdicts.retain(|(author, _)| *author != review.author);
        if state != "DISMISSED" {
            verdicts.push((review.author.as_str(), state));
        }
    }
    ["CHANGES_REQUESTED", "APPROVED"]
        .into_iter()
        .find(|wanted| verdicts.iter().any(|(_, state)| state == wanted))
        .map(str::to_string)
}

/// The inbox's rows as the queue's [`PrSnapshots`].
struct InboxQueuePrSnapshots {
    inbox: Arc<dyn GithubInboxReads>,
}

#[async_trait]
impl PrSnapshots for InboxQueuePrSnapshots {
    async fn snapshot(&self, repo: &str, number: u64) -> Result<PrSnapshot, String> {
        let slug = slug_of(repo)?;
        let (pr, checks, conversation) = read_pr_rows(&*self.inbox, &slug, number).await?;
        Ok(queue_pr_snapshot(&pr, &checks, &conversation))
    }
}

/// `owner/name` as the inbox names a repository.
pub(crate) fn slug_of(repo: &str) -> Result<RepoSlug, String> {
    match repo.split_once('/') {
        Some((owner, name)) if !owner.is_empty() && !name.is_empty() && !name.contains('/') => {
            Ok(RepoSlug {
                owner: owner.to_string(),
                name: name.to_string(),
            })
        }
        _ => Err(format!("{repo:?} is not an owner/name repository")),
    }
}

/// The queue's [`PrSnapshots`] over `inbox` — the host's own, or a suite's stand-in.
pub fn queue_pr_snapshots_over(inbox: Arc<dyn GithubInboxReads>) -> Arc<dyn PrSnapshots> {
    Arc::new(InboxQueuePrSnapshots { inbox })
}

impl DaemonSessionHost {
    /// The GitHub inbox the host reads pull requests through, or `None` on a host with none —
    /// what the queue's PR sync subscribes to.
    pub fn github_inbox(&self) -> Option<Arc<dyn GithubInboxReads>> {
        self.installs
            .trunk_watching
            .as_ref()
            .map(|watching| watching.inbox_reads())
    }

    /// The queue's [`PrSnapshots`] over the host's inbox, or `None` on a host with none.
    pub fn queue_pr_snapshots(&self) -> Option<Arc<dyn PrSnapshots>> {
        self.github_inbox().map(queue_pr_snapshots_over)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_github_api::api::pr_api::{CheckStatus, PrReview};

    fn a_pr(state: GithubPrState) -> PrDetail {
        PrDetail {
            number: 42,
            url: "https://github.com/acme/app/pull/42".to_string(),
            title: "Add login".to_string(),
            body: String::new(),
            state,
            base_branch: "main".to_string(),
            head_branch: "feat/login".to_string(),
            head_sha: "aaaa111".to_string(),
            merge_commit_sha: None,
            mergeable: Some(true),
            mergeable_state: "clean".to_string(),
            additions: 0,
            deletions: 0,
            changed_files: 0,
        }
    }

    fn a_run(name: &str, status: CheckStatus, conclusion: &str) -> CheckRun {
        CheckRun {
            name: name.to_string(),
            status,
            conclusion: conclusion.to_string(),
            ..CheckRun::default()
        }
    }

    fn a_review(author: &str, state: &str) -> PrReview {
        PrReview {
            id: 1,
            author: author.to_string(),
            state: state.to_string(),
            body: String::new(),
            submitted_at: String::new(),
        }
    }

    fn reviewed(reviews: Vec<PrReview>) -> PrConversation {
        PrConversation {
            reviews,
            review_comments: vec![],
            issue_comments: vec![],
        }
    }

    fn snapshot_of(
        state: GithubPrState,
        checks: &[CheckRun],
        reviews: Vec<PrReview>,
    ) -> PrSnapshot {
        queue_pr_snapshot(&a_pr(state), checks, &reviewed(reviews))
    }

    #[test]
    fn a_draft_pr_is_a_draft_and_a_merged_one_is_merged() {
        assert_eq!(
            snapshot_of(GithubPrState::Draft, &[], vec![]).state,
            PrState::Draft
        );
        assert_eq!(
            snapshot_of(GithubPrState::Merged, &[], vec![]).state,
            PrState::Merged
        );
    }

    #[test]
    fn checks_still_running_read_as_running_and_failed_ones_name_themselves() {
        let running = [a_run("test", CheckStatus::InProgress, "")];
        let failed = [
            a_run("lint", CheckStatus::Completed, "failure"),
            a_run("test", CheckStatus::Completed, "success"),
        ];

        assert_eq!(
            snapshot_of(GithubPrState::Open, &running, vec![]).checks,
            PrChecks::Running
        );
        assert_eq!(
            snapshot_of(GithubPrState::Open, &failed, vec![]).checks,
            PrChecks::Failed {
                names: vec!["lint".to_string()]
            }
        );
        assert_eq!(
            snapshot_of(GithubPrState::Open, &[], vec![]).checks,
            PrChecks::None
        );
    }

    #[test]
    fn a_reviewer_who_asked_for_changes_then_approved_counts_as_approving() {
        let reviews = vec![
            a_review("ada", "CHANGES_REQUESTED"),
            a_review("ada", "APPROVED"),
            a_review("ada", "COMMENTED"),
        ];

        assert_eq!(
            snapshot_of(GithubPrState::Open, &[], reviews)
                .review
                .as_deref(),
            Some("APPROVED")
        );
    }

    #[test]
    fn one_reviewer_asking_for_changes_outweighs_another_approving() {
        let reviews = vec![
            a_review("ada", "APPROVED"),
            a_review("bob", "CHANGES_REQUESTED"),
        ];

        assert_eq!(
            snapshot_of(GithubPrState::Open, &[], reviews)
                .review
                .as_deref(),
            Some("CHANGES_REQUESTED")
        );
    }

    #[test]
    fn a_dismissed_review_withdraws_its_verdict() {
        let reviews = vec![a_review("ada", "APPROVED"), a_review("ada", "DISMISSED")];

        assert_eq!(snapshot_of(GithubPrState::Open, &[], reviews).review, None);
    }

    #[test]
    fn a_repository_is_named_owner_slash_name() {
        assert_eq!(
            slug_of("acme/app"),
            Ok(RepoSlug {
                owner: "acme".to_string(),
                name: "app".to_string()
            })
        );
        assert!(slug_of("acme").is_err());
        assert!(slug_of("acme/app/extra").is_err());
    }
}
