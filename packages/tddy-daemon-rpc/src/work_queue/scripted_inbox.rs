//! A scripted GitHub inbox for the work queue's unit tests: it answers the stack and pull requests
//! a test gives it, announces a stack change when the test makes one, and refuses to be asked
//! anything it was not given.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use tddy_github_api::api::pr_api::{CheckRun, PrDetail};
use tddy_github_api::api::stacks::GithubStack;
use tddy_github_inbox_api::api::{
    Cached, EventKind, GithubInboxReads, InboxError, InboxEvent, InboxSubscription, PrCommit,
    PrConversation, RepoSlug, RowKey, StackWatchGuard,
};
use tokio::sync::mpsc;

#[derive(Default)]
pub(super) struct ScriptedInbox {
    stack: Mutex<Option<GithubStack>>,
    pulls: HashMap<u64, PrDetail>,
    subscribers: Mutex<Vec<mpsc::UnboundedSender<InboxEvent>>>,
    stack_reads: Mutex<usize>,
}

fn cached<T>(value: T) -> Cached<T> {
    Cached {
        value,
        fetched_at_unix_ms: 0,
        etag: None,
    }
}

impl ScriptedInbox {
    /// An inbox whose stack reads answer `stack` until it changes upstream.
    pub(super) fn holding(stack: GithubStack) -> Self {
        Self {
            stack: Mutex::new(Some(stack)),
            ..Self::default()
        }
    }

    pub(super) fn with_pull(mut self, pull: PrDetail) -> Self {
        self.pulls.insert(pull.number, pull);
        self
    }

    /// The stack becomes `stack` on GitHub, and `repo`'s subscribers hear of it.
    pub(super) fn changes_upstream(&self, repo: &RepoSlug, stack: GithubStack) {
        let number = stack.number;
        *self.stack.lock().unwrap() = Some(stack);
        for subscriber in self.subscribers.lock().unwrap().iter() {
            // A follower that has stopped dropped its end.
            let _ = subscriber.send(InboxEvent {
                repo: repo.clone(),
                kind: EventKind::Stack,
                row: RowKey::Stack { number },
            });
        }
    }

    /// How many times the stack was read.
    pub(super) fn stack_reads(&self) -> usize {
        *self.stack_reads.lock().unwrap()
    }
}

#[async_trait]
impl GithubInboxReads for ScriptedInbox {
    fn subscribe(&self, _repo: &RepoSlug, _kinds: &[EventKind]) -> InboxSubscription {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.subscribers.lock().unwrap().push(sender);
        InboxSubscription::new(receiver)
    }

    async fn pr(&self, _repo: &RepoSlug, number: u64) -> Result<Cached<PrDetail>, InboxError> {
        let pull = self
            .pulls
            .get(&number)
            .unwrap_or_else(|| panic!("the inbox was asked for PR #{number}"));
        Ok(cached(pull.clone()))
    }

    async fn pr_for_head(
        &self,
        _repo: &RepoSlug,
        branch: &str,
    ) -> Result<Cached<Option<PrDetail>>, InboxError> {
        panic!("the inbox was asked for the PR of {branch}")
    }

    fn peek_pr_for_head(
        &self,
        _repo: &RepoSlug,
        _branch: &str,
    ) -> Option<Cached<Option<PrDetail>>> {
        None
    }

    async fn checks_at(
        &self,
        _repo: &RepoSlug,
        sha: &str,
    ) -> Result<Cached<Vec<CheckRun>>, InboxError> {
        panic!("the inbox was asked for the checks at {sha}")
    }

    async fn conversation(
        &self,
        _repo: &RepoSlug,
        number: u64,
    ) -> Result<Cached<PrConversation>, InboxError> {
        panic!("the inbox was asked for the conversation of #{number}")
    }

    async fn pr_commits(
        &self,
        _repo: &RepoSlug,
        number: u64,
        _head_sha: &str,
    ) -> Result<Cached<Vec<PrCommit>>, InboxError> {
        panic!("the inbox was asked for the commits of #{number}")
    }

    async fn stack(
        &self,
        _repo: &RepoSlug,
        number: u64,
    ) -> Result<Cached<GithubStack>, InboxError> {
        let stack = self
            .stack
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| panic!("the inbox was asked for stack #{number}"));
        *self.stack_reads.lock().unwrap() += 1;
        Ok(cached(stack))
    }

    fn watch_stack(&self, _repo: &RepoSlug, _number: u64, _now_unix_ms: u64) -> StackWatchGuard {
        Box::new(())
    }
}
