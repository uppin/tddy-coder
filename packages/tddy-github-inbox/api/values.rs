//! The values a reader of the inbox names: what kind of change happened, which row it touched,
//! what a cached row holds, and what a subscription delivers.

use tddy_github_api::api::pr_api::{PrIssueComment, PrReview, PrReviewComment};
use tddy_github_api::api::trunk_feed::RepoSlug;
use tokio::sync::mpsc;

/// What kind of change a subscriber hears about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// A pull request opened, edited, retargeted, synchronized, merged or closed.
    Pr,
    /// A check run at some head changed status or concluded.
    Checks,
    /// A review, review comment or conversation comment was added or changed.
    Comments,
    /// A branch moved.
    Push,
    /// `#pr-groups` 4/5: a watched GitHub stack's membership or order changed.
    Stack,
}

/// One cached row of a repository.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RowKey {
    Pr {
        number: u64,
    },
    PrForHead {
        branch: String,
    },
    ChecksAt {
        sha: String,
    },
    Conversation {
        number: u64,
    },
    PrCommits {
        number: u64,
        head_sha: String,
    },
    BranchCommits {
        branch: String,
    },
    /// `#pr-groups` 4/5: a registered GitHub stack (`GET repos/{o}/{r}/stacks/{n}`).
    Stack {
        number: u64,
    },
}

impl RowKey {
    /// The kind of change a subscriber hears when this row changes.
    pub fn event_kind(&self) -> EventKind {
        match self {
            RowKey::Pr { .. } | RowKey::PrForHead { .. } | RowKey::PrCommits { .. } => {
                EventKind::Pr
            }
            RowKey::ChecksAt { .. } => EventKind::Checks,
            RowKey::Conversation { .. } => EventKind::Comments,
            RowKey::BranchCommits { .. } => EventKind::Push,
            RowKey::Stack { .. } => EventKind::Stack,
        }
    }
}

/// A row's value as last read, with the ETag that revalidates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached<T> {
    pub value: T,
    pub fetched_at_unix_ms: u64,
    pub etag: Option<String>,
}

/// A PR's reviews (with their state), review comments and conversation comments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrConversation {
    pub reviews: Vec<PrReview>,
    pub review_comments: Vec<PrReviewComment>,
    pub issue_comments: Vec<PrIssueComment>,
}

/// One commit of a PR, as its commit list reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrCommit {
    pub sha: String,
    pub author_name: String,
    /// ISO-8601 author date (survives a rebase; the SHA does not).
    pub author_date: String,
    /// The first line of the message.
    pub subject: String,
}

/// What a subscriber is told: a row of `repo` changed, of kind `kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxEvent {
    pub repo: RepoSlug,
    pub kind: EventKind,
    pub row: RowKey,
}

/// Why an inbox read produced no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboxError {
    /// No credential reads this repository, or GitHub could not be reached.
    Unavailable(String),
    /// The quota is spent and nothing is cached for this row.
    RateLimited { reset_at_unix_s: u64 },
    /// GitHub answered 404.
    NotFound,
}

impl InboxError {
    /// What an operator reads when the inbox could not produce a row.
    pub fn reason(&self) -> String {
        match self {
            InboxError::Unavailable(reason) => reason.clone(),
            InboxError::RateLimited { reset_at_unix_s } => {
                format!("GitHub's rate limit is spent until {reset_at_unix_s} (unix seconds)")
            }
            InboxError::NotFound => "GitHub answered 404".to_string(),
        }
    }
}

/// A subscription: the events of one repository, filtered to some kinds. Dropping it unsubscribes;
/// a repository with no subscriber left stops its feed.
pub struct InboxSubscription {
    receiver: mpsc::UnboundedReceiver<InboxEvent>,
}

impl InboxSubscription {
    pub fn new(receiver: mpsc::UnboundedReceiver<InboxEvent>) -> Self {
        Self { receiver }
    }

    /// The next event already delivered, without waiting.
    pub fn try_next(&mut self) -> Option<InboxEvent> {
        self.receiver.try_recv().ok()
    }

    /// The next event, waiting for it; `None` once the inbox is gone.
    pub async fn next(&mut self) -> Option<InboxEvent> {
        self.receiver.recv().await
    }
}
