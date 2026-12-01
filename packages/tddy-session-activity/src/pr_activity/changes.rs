//! What changed between two snapshots of one pull request, and the line that says it. Split from
//! `pr_activity` by its file gate (`docs/dev/changesets/2026-11-30-watch-any-activity.md`), and
//! re-exported from there, so every path that names a change keeps working.

/// A repository, `owner/name`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PrRepo {
    pub owner: String,
    pub name: String,
}

/// One session subscribed to one pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSubscription {
    pub session_id: String,
    pub os_user: String,
    pub project_id: String,
    pub repo: PrRepo,
    pub number: u64,
}

/// A pull request's lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Closed,
    Merged,
}

/// The settled verdict of a head commit's check runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecksState {
    /// At least one run is queued or in progress.
    Pending,
    /// Every run finished and none failed.
    Passed,
    /// Every run finished; these failed (names, sorted).
    Failed { failing: Vec<String> },
}

/// What the watcher compares: one PR as the inbox last answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSnapshot {
    pub number: u64,
    pub title: String,
    pub state: PrState,
    pub draft: bool,
    pub head_sha: String,
    /// The merge commit, when merged.
    pub merge_sha: Option<String>,
    /// `None` when the head has no check runs (yet).
    pub checks: Option<ChecksState>,
    /// Submitted reviews, by `(author, state)` in submission order (`APPROVED`,
    /// `CHANGES_REQUESTED`, `COMMENTED`).
    pub reviews: Vec<(String, String)>,
    /// Issue comments plus review comments.
    pub comment_count: u32,
}

impl PrSnapshot {
    /// Whether the PR has settled: merged or closed. Such a PR is still watched — for
    /// [`SETTLED_WATCH`] — and then dropped.
    pub(super) fn settled(&self) -> bool {
        matches!(self.state, PrState::Closed | PrState::Merged)
    }
}

/// One change between two snapshots of a PR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrChange {
    Merged {
        sha: Option<String>,
    },
    Closed,
    Reopened,
    ReadyForReview,
    ConvertedToDraft,
    /// The head moved (a push or a force-push), short SHAs.
    HeadPushed {
        from: String,
        to: String,
    },
    /// The head's checks settled — reported once per head, on the move out of `Pending` (or
    /// straight to settled).
    ChecksPassed,
    ChecksFailed {
        failing: Vec<String>,
    },
    /// A review was submitted.
    Reviewed {
        author: String,
        state: String,
    },
    /// `count` new comments.
    Commented {
        count: u32,
    },
}

/// The changes from `before` to `after`, in the order above. `before == None` is the baseline:
/// no changes.
pub fn pr_changes(before: Option<&PrSnapshot>, after: &PrSnapshot) -> Vec<PrChange> {
    let Some(before) = before else {
        return vec![];
    };
    let mut changes = Vec::new();

    match (before.state, after.state) {
        (PrState::Open, PrState::Merged) | (PrState::Closed, PrState::Merged) => {
            changes.push(PrChange::Merged {
                sha: after.merge_sha.clone(),
            });
        }
        (PrState::Open, PrState::Closed) | (PrState::Merged, PrState::Closed) => {
            changes.push(PrChange::Closed);
        }
        (PrState::Closed, PrState::Open) | (PrState::Merged, PrState::Open) => {
            changes.push(PrChange::Reopened);
        }
        (PrState::Open | PrState::Closed | PrState::Merged, _) => {}
    }

    match (before.draft, after.draft) {
        (true, false) => changes.push(PrChange::ReadyForReview),
        (false, true) => changes.push(PrChange::ConvertedToDraft),
        _ => {}
    }

    if before.head_sha != after.head_sha {
        changes.push(PrChange::HeadPushed {
            from: short(&before.head_sha).to_string(),
            to: short(&after.head_sha).to_string(),
        });
    }

    // Once per head: announced on the move out of unsettled, or when a new head already answers
    // settled. A settled head that settles differently announces nothing more.
    let head_moved = before.head_sha != after.head_sha;
    let before_settled = matches!(
        before.checks,
        Some(ChecksState::Passed) | Some(ChecksState::Failed { .. })
    );
    if !before_settled || head_moved {
        match &after.checks {
            Some(ChecksState::Passed) => changes.push(PrChange::ChecksPassed),
            Some(ChecksState::Failed { failing }) => {
                changes.push(PrChange::ChecksFailed {
                    failing: failing.clone(),
                });
            }
            _ => {}
        }
    }

    for review in &after.reviews {
        if !before.reviews.contains(review) {
            changes.push(PrChange::Reviewed {
                author: review.0.clone(),
                state: review.1.clone(),
            });
        }
    }
    if after.comment_count > before.comment_count {
        changes.push(PrChange::Commented {
            count: after.comment_count - before.comment_count,
        });
    }

    changes
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// The one line `change` of `pr` in `repo` is announced as, e.g.
/// `acme/app#42 (Add login): checks failed: lint, test`.
pub fn pr_activity_text(repo: &PrRepo, pr: &PrSnapshot, change: &PrChange) -> String {
    let what = match change {
        PrChange::Merged { sha } => match sha {
            Some(sha) => format!("merged as {}", short(sha)),
            None => "merged".to_string(),
        },
        PrChange::Closed => "closed".to_string(),
        PrChange::Reopened => "reopened".to_string(),
        PrChange::ReadyForReview => "ready for review".to_string(),
        PrChange::ConvertedToDraft => "converted to draft".to_string(),
        PrChange::HeadPushed { from, to } => format!("pushed {from} -> {to}"),
        PrChange::ChecksPassed => "checks passed".to_string(),
        PrChange::ChecksFailed { failing } => format!("checks failed: {}", failing.join(", ")),
        PrChange::Reviewed { author, state } => format!("reviewed by {author}: {state}"),
        PrChange::Commented { count } => {
            format!("{count} new comment{}", if *count == 1 { "" } else { "s" })
        }
    };
    format!(
        "{}/{}#{} ({}): {what}",
        repo.owner, repo.name, pr.number, pr.title
    )
}
