//! The daemon's GitHub inbox (`#workqueue` 2/14).
//!
//! **One inbox per repository**: it reads the repository's activity feed conditionally (a `304`
//! costs nothing; `X-Poll-Interval` is honoured), sweeps recently updated pull requests on a slower
//! cadence for what the feed misses, and polls check runs only for heads whose checks are still
//! queued or running. What it reads lands in **rows** — a PR, the PR for a head branch, the checks at
//! a commit, a PR's conversation, a PR's commits, a branch's newest commits — each kept with its own
//! ETag. An event **invalidates** exactly the rows it affects; the next read revalidates with the
//! stored ETag. Concurrent reads of one stale row make **one** request. Subscribers register for a
//! repository and the **event kinds** they want, and hear when a matching row changes.
//!
//! The feed's schedule is driven by injected time (`step(now)`), so it is tested without sleeping.
//! Reads use the system clock: a row's freshness while no subscriber's feed keeps it fresh, and the
//! pause a spent quota puts on reads.

pub use tddy_github_inbox_api::api;

pub use api::{
    Cached, EventKind, GithubInboxReads, InboxError, InboxEvent, InboxSubscription, PrCommit,
    PrConversation, RowKey, StackWatchGuard,
};

mod feed;
mod in_flight;
mod pacing;
pub mod paths;
mod reads;
mod repo;
mod rows;
mod subscriptions;
mod trunk;

use std::sync::Arc;

use std::collections::HashMap;
use std::sync::Mutex;

use tddy_github_api::api::conditional::{ConditionalRead, RateLimit};
use tddy_github_api::api::pr_api::{CheckRun, PrDetail};
pub use tddy_github_api::api::trunk_feed::{RepoSlug, TrunkCommit};

use repo::RepoInbox;
use rows::{RowValue, Tally};

pub use trunk::InboxTrunkFeed;

/// `#pr-groups` 4/5: how often a watched stack is revalidated.
pub const STACK_POLL_INTERVAL_MS: u64 = 60_000;

/// Keeps one stack on the inbox's stack poll list; dropping it takes the stack off.
pub struct StackWatch {
    inbox: Arc<repo::RepoInbox>,
    number: u64,
}

impl Drop for StackWatch {
    fn drop(&mut self) {
        let mut state = self.inbox.state();
        state.watched_stacks.remove(&self.number);
        // The last watch is gone: the next one anchors a fresh cadence.
        if state.watched_stacks.is_empty() {
            state.pacing.stacks_unwatched();
        }
    }
}

/// Below this many remaining requests the feed stops polling until the rate-limit window resets;
/// reads keep answering from their cached rows.
pub const LOW_QUOTA_REMAINING: u32 = 100;

/// Which transport reads a repository — the project's vault account over REST, or the host's `gh`.
/// Resolved on every read, so a rotated credential is picked up without a restart.
pub trait RepoReaders: Send + Sync {
    fn reader_for(&self, repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError>;
}

/// What one `step` did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepReport {
    /// GitHub requests the step made, across every repository.
    pub requests: u32,
    /// When the next step has something to do.
    pub next_step_at_unix_ms: Option<u64>,
    /// The tightest rate limit any answer reported.
    pub rate_limit: Option<RateLimit>,
}

/// The daemon's GitHub inbox. One per daemon; every repository it reads has its own feed inside.
pub struct GithubInbox {
    readers: Arc<dyn RepoReaders>,
    repos: Mutex<HashMap<RepoSlug, Arc<RepoInbox>>>,
}

/// Narrow a row to the value type its key promises.
fn typed<T>(
    cached: Cached<RowValue>,
    pick: impl FnOnce(RowValue) -> Option<T>,
) -> Result<Cached<T>, InboxError> {
    let Cached {
        value,
        fetched_at_unix_ms,
        etag,
    } = cached;
    let value = pick(value)
        .ok_or_else(|| InboxError::Unavailable("a row held a value of another kind".to_string()))?;
    Ok(Cached {
        value,
        fetched_at_unix_ms,
        etag,
    })
}

impl GithubInbox {
    pub fn new(readers: Arc<dyn RepoReaders>) -> Self {
        Self {
            readers,
            repos: Mutex::new(HashMap::new()),
        }
    }

    fn repo(&self, repo: &RepoSlug) -> Arc<RepoInbox> {
        self.repos
            .lock()
            .expect("repository table poisoned")
            .entry(repo.clone())
            .or_insert_with(|| Arc::new(RepoInbox::new(repo.clone(), self.readers.clone())))
            .clone()
    }

    /// Hear about `kinds` of change in `repo`. The repository's feed starts with its first subscriber.
    pub fn subscribe(&self, repo: &RepoSlug, kinds: &[EventKind]) -> InboxSubscription {
        self.repo(repo).state().subscribers.add(kinds)
    }

    /// Advance every repository's feed to `now_unix_ms`: events (conditional), the sweep, the
    /// pending-check poll, pacing by `X-Poll-Interval` and the rate limit. A repository nobody
    /// subscribes to is not read.
    pub async fn step(&self, now_unix_ms: u64) -> StepReport {
        let repos: Vec<Arc<RepoInbox>> = self
            .repos
            .lock()
            .expect("repository table poisoned")
            .values()
            .cloned()
            .collect();
        let mut tally = Tally::default();
        let mut next_step_at: Option<u64> = None;
        for inbox in repos {
            if !inbox.state().subscribers.any_listening() {
                continue;
            }
            feed::step_repo(&inbox, now_unix_ms, &mut tally).await;
            let state = inbox.state();
            let due = state.pacing.next_due(
                !state.pending_check_rows().is_empty(),
                !state.watched_stacks.is_empty(),
            );
            next_step_at = Some(next_step_at.map_or(due, |earliest| earliest.min(due)));
        }
        StepReport {
            requests: tally.requests,
            next_step_at_unix_ms: next_step_at,
            rate_limit: tally.rate_limit,
        }
    }

    /// A pull request by number.
    pub async fn pr(&self, repo: &RepoSlug, number: u64) -> Result<Cached<PrDetail>, InboxError> {
        let row = self.repo(repo).read(&RowKey::Pr { number }).await?;
        typed(row, |value| match value {
            RowValue::Pr(pr) => Some(pr),
            _ => None,
        })
    }

    /// The pull request whose head is `branch` (open or not), `None` when there is none.
    pub async fn pr_for_head(
        &self,
        repo: &RepoSlug,
        branch: &str,
    ) -> Result<Cached<Option<PrDetail>>, InboxError> {
        let key = RowKey::PrForHead {
            branch: branch.to_string(),
        };
        typed(self.repo(repo).read(&key).await?, |value| match value {
            RowValue::PrForHead(pr) => Some(pr),
            _ => None,
        })
    }

    /// What is cached for `branch`'s PR, without any request — for callers that must never wait on
    /// GitHub (session listing).
    pub fn peek_pr_for_head(
        &self,
        repo: &RepoSlug,
        branch: &str,
    ) -> Option<Cached<Option<PrDetail>>> {
        let key = RowKey::PrForHead {
            branch: branch.to_string(),
        };
        let row = self.repo(repo).peek(&key)?;
        typed(row, |value| match value {
            RowValue::PrForHead(pr) => Some(pr),
            _ => None,
        })
        .ok()
    }

    /// The check runs at `sha`. A head with a queued or running run joins the pending-check poll.
    pub async fn checks_at(
        &self,
        repo: &RepoSlug,
        sha: &str,
    ) -> Result<Cached<Vec<CheckRun>>, InboxError> {
        let key = RowKey::ChecksAt {
            sha: sha.to_string(),
        };
        typed(self.repo(repo).read(&key).await?, |value| match value {
            RowValue::Checks(runs) => Some(runs),
            _ => None,
        })
    }

    /// A PR's reviews (with state), review comments and conversation comments.
    pub async fn conversation(
        &self,
        repo: &RepoSlug,
        number: u64,
    ) -> Result<Cached<PrConversation>, InboxError> {
        let key = RowKey::Conversation { number };
        typed(self.repo(repo).read(&key).await?, |value| match value {
            RowValue::Conversation(conversation) => Some(conversation),
            _ => None,
        })
    }

    /// A PR's commits at `head_sha` — read once per head.
    pub async fn pr_commits(
        &self,
        repo: &RepoSlug,
        number: u64,
        head_sha: &str,
    ) -> Result<Cached<Vec<PrCommit>>, InboxError> {
        let key = RowKey::PrCommits {
            number,
            head_sha: head_sha.to_string(),
        };
        typed(self.repo(repo).read(&key).await?, |value| match value {
            RowValue::PrCommits(commits) => Some(commits),
            _ => None,
        })
    }

    /// `#pr-groups` 4/5: registered stack `number`, its pull requests bottom first.
    pub async fn stack(
        &self,
        repo: &RepoSlug,
        number: u64,
    ) -> Result<Cached<tddy_github_api::api::stacks::GithubStack>, InboxError> {
        let key = RowKey::Stack { number };
        typed(self.repo(repo).read(&key).await?, |value| match value {
            RowValue::Stack(stack) => Some(stack),
            _ => None,
        })
    }

    /// `#pr-groups` 4/5: keep stack `number` of `repo` on the stack poll list while the returned
    /// guard lives. The feed revalidates every watched stack on its own cadence — the first one
    /// [`STACK_POLL_INTERVAL_MS`] after `now_unix_ms`, the moment this watch is taken, and then
    /// after every poll — because GitHub's events feed carries no stack event — and announces a
    /// changed one as [`EventKind::Stack`]. A `304` costs no event.
    pub fn watch_stack(&self, repo: &RepoSlug, number: u64, now_unix_ms: u64) -> StackWatch {
        let repo_inbox = self.repo(repo);
        {
            let mut state = repo_inbox.state();
            state.watched_stacks.insert(number);
            state.pacing.stack_watched(now_unix_ms);
        }
        StackWatch {
            inbox: Arc::clone(&repo_inbox),
            number,
        }
    }

    /// `branch`'s newest commits, newest first (the trunk watch's source).
    pub async fn branch_commits(
        &self,
        repo: &RepoSlug,
        branch: &str,
    ) -> Result<Cached<Vec<TrunkCommit>>, InboxError> {
        let key = RowKey::BranchCommits {
            branch: branch.to_string(),
        };
        typed(self.repo(repo).read(&key).await?, |value| match value {
            RowValue::BranchCommits(commits) => Some(commits),
            _ => None,
        })
    }
}
