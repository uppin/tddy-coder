//! `#pr-groups` 4/5: the inbox reads a registered GitHub stack as a row and, while the stack is
//! watched, revalidates it on its own cadence — GitHub's events feed carries no stack event — and
//! announces a change to it once. A `304` costs no event; an unwatched stack is not polled.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_github_api::api::conditional::{ConditionalAnswer, ConditionalRead, GithubReadError};
use tddy_github_inbox::{
    paths, EventKind, GithubInbox, InboxError, InboxEvent, InboxSubscription, RepoReaders,
    RepoSlug, RowKey, STACK_POLL_INTERVAL_MS,
};

const T0: u64 = 1_795_000_000_000;

fn the_repo() -> RepoSlug {
    RepoSlug {
        owner: "acme".to_string(),
        name: "app".to_string(),
    }
}

/// GitHub answering each path from a queue (the last answer repeats), recording each request's ETag.
#[derive(Default)]
struct AScriptedGithub {
    answers: Mutex<HashMap<String, VecDeque<ConditionalAnswer>>>,
    requests: Mutex<Vec<(String, Option<String>)>>,
}

impl AScriptedGithub {
    fn answering(self, path: String, answer: ConditionalAnswer) -> Self {
        self.answers
            .lock()
            .unwrap()
            .entry(path)
            .or_default()
            .push_back(answer);
        self
    }

    fn requests_to(&self, path: &str) -> Vec<Option<String>> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, _)| p == path)
            .map(|(_, etag)| etag.clone())
            .collect()
    }
}

#[async_trait]
impl ConditionalRead for AScriptedGithub {
    async fn get(
        &self,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<ConditionalAnswer, GithubReadError> {
        self.requests
            .lock()
            .unwrap()
            .push((path.to_string(), if_none_match.map(str::to_string)));
        let mut answers = self.answers.lock().unwrap();
        let queue = answers
            .get_mut(path)
            .unwrap_or_else(|| panic!("unscripted request to {path}"));
        Ok(if queue.len() > 1 {
            queue.pop_front().unwrap()
        } else {
            queue.front().cloned().expect("an answer")
        })
    }
}

struct ReadsThrough(Arc<AScriptedGithub>);

impl RepoReaders for ReadsThrough {
    fn reader_for(&self, _repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError> {
        Ok(self.0.clone())
    }
}

fn modified(body: impl Into<String>, etag: &str) -> ConditionalAnswer {
    ConditionalAnswer::Modified {
        body: body.into(),
        etag: Some(etag.to_string()),
        poll_interval_ms: Some(60_000),
        rate_limit: None,
    }
}

fn not_modified() -> ConditionalAnswer {
    ConditionalAnswer::NotModified {
        poll_interval_ms: Some(60_000),
        rate_limit: None,
    }
}

/// Stack #1100 holding `pulls`, bottom first.
fn stack_json(pulls: &[u64]) -> String {
    let pulls: Vec<String> = pulls
        .iter()
        .map(|n| {
            format!(
                r#"{{"number":{n},"state":"open","draft":true,"merged_at":null,"html_url":"https://github.com/acme/app/pull/{n}","head":{{"ref":"feat/{n}","sha":"sha-{n}"}},"base":{{"ref":"master"}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"number":1100,"url":"https://api.github.com/repos/acme/app/stacks/1100","base":{{"ref":"master"}},"open":true,"pull_requests":[{}]}}"#,
        pulls.join(",")
    )
}

/// A GitHub whose events feed is quiet and whose stack #1100 answers `stack` in turn.
fn a_github_with_stack(stack: Vec<ConditionalAnswer>) -> Arc<AScriptedGithub> {
    let repo = the_repo();
    let mut github = AScriptedGithub::default()
        .answering(paths::events(&repo), modified("[]", "e1"))
        .answering(paths::events(&repo), not_modified());
    for answer in stack {
        github = github.answering(paths::stack(&repo, 1100), answer);
    }
    Arc::new(github)
}

fn drained(subscription: &mut InboxSubscription) -> Vec<InboxEvent> {
    std::iter::from_fn(|| subscription.try_next()).collect()
}

#[tokio::test]
async fn a_stack_reads_into_its_pulls_bottom_first() {
    // Given
    let github = a_github_with_stack(vec![modified(stack_json(&[1096, 1097]), "s1")]);
    let inbox = GithubInbox::new(Arc::new(ReadsThrough(github)));

    // When
    let stack = inbox
        .stack(&the_repo(), 1100)
        .await
        .expect("the stack reads");

    // Then
    assert_eq!(
        stack
            .value
            .pulls
            .iter()
            .map(|p| p.number)
            .collect::<Vec<_>>(),
        vec![1096, 1097]
    );
}

#[tokio::test]
async fn a_watched_stack_is_revalidated_with_its_etag_on_the_stack_cadence() {
    // Given — stack #1100 read once and watched
    let repo = the_repo();
    let github = a_github_with_stack(vec![
        modified(stack_json(&[1096, 1097]), "s1"),
        not_modified(),
    ]);
    let inbox = GithubInbox::new(Arc::new(ReadsThrough(github.clone())));
    let _subscriber = inbox.subscribe(&repo, &[EventKind::Stack]);
    inbox.stack(&repo, 1100).await.expect("the stack reads");
    let _watch = inbox.watch_stack(&repo, 1100, T0);

    // When — a step before the cadence is due, then one after
    inbox.step(T0).await;
    inbox.step(T0 + STACK_POLL_INTERVAL_MS).await;

    // Then — one conditional revalidation, carrying the stored ETag
    assert_eq!(
        github.requests_to(&paths::stack(&repo, 1100)),
        vec![None, Some("s1".to_string())]
    );
}

#[tokio::test]
async fn a_changed_stack_is_announced_once_and_an_unchanged_one_never() {
    // Given — #1110 joins the stack upstream, then nothing changes
    let repo = the_repo();
    let github = a_github_with_stack(vec![
        modified(stack_json(&[1096, 1097]), "s1"),
        modified(stack_json(&[1096, 1097, 1110]), "s2"),
        not_modified(),
    ]);
    let inbox = GithubInbox::new(Arc::new(ReadsThrough(github)));
    let mut subscriber = inbox.subscribe(&repo, &[EventKind::Stack]);
    inbox.stack(&repo, 1100).await.expect("the stack reads");
    let _watch = inbox.watch_stack(&repo, 1100, T0);

    // When
    inbox.step(T0 + STACK_POLL_INTERVAL_MS).await;
    let after_the_change = drained(&mut subscriber);
    inbox.step(T0 + 2 * STACK_POLL_INTERVAL_MS).await;
    let after_a_304 = drained(&mut subscriber);

    // Then
    assert_eq!(
        (after_the_change, after_a_304),
        (
            vec![InboxEvent {
                repo: repo.clone(),
                kind: EventKind::Stack,
                row: RowKey::Stack { number: 1100 },
            }],
            vec![]
        )
    );
}

#[tokio::test]
async fn an_unwatched_stack_is_not_polled() {
    // Given — read once; the watch is dropped right away
    let repo = the_repo();
    let github = a_github_with_stack(vec![modified(stack_json(&[1096]), "s1")]);
    let inbox = GithubInbox::new(Arc::new(ReadsThrough(github.clone())));
    let _subscriber = inbox.subscribe(&repo, &[EventKind::Stack]);
    inbox.stack(&repo, 1100).await.expect("the stack reads");
    drop(inbox.watch_stack(&repo, 1100, T0));

    // When
    inbox.step(T0 + STACK_POLL_INTERVAL_MS).await;
    inbox.step(T0 + 2 * STACK_POLL_INTERVAL_MS).await;

    // Then — only the read itself
    assert_eq!(github.requests_to(&paths::stack(&repo, 1100)), vec![None]);
}
