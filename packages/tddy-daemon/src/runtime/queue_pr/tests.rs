//! The queue's PR sync on the daemon: what names a PR from an inbox event, and the flow from an
//! assignment (or a restart that finds one stored) to a change on the item.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_core::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_core::session_work_queue::SessionWorkQueues;
use tddy_github_api::api::pr_api::{CheckRun, PrDetail, PrState};
use tddy_github_api::api::stacks::GithubStack;
use tddy_github_inbox_api::api::{
    Cached, EventKind, GithubInboxReads, InboxError, InboxEvent, InboxSubscription, PrCommit,
    PrConversation, RepoSlug, RowKey, StackWatchGuard,
};
use tddy_session_lifecycle::connection_service::queue_pr_snapshots_over;
use tddy_session_lifecycle::queue_state_sync::SharedBus;
use tokio::sync::mpsc;

use super::*;

fn event(row: RowKey) -> InboxEvent {
    InboxEvent {
        repo: slug_of("acme/app").unwrap(),
        kind: EventKind::Pr,
        row,
    }
}

fn watching() -> Vec<(u64, String)> {
    vec![(42, "aaa".to_string())]
}

#[test]
fn a_pr_row_names_its_pr_only_while_it_is_watched() {
    assert_eq!(
        pr_named_by(&event(RowKey::Pr { number: 42 }), &watching(), |_| None),
        Some(42)
    );
    assert_eq!(
        pr_named_by(&event(RowKey::Pr { number: 7 }), &watching(), |_| None),
        None
    );
}

#[test]
fn a_checks_row_names_the_watched_pr_at_that_head() {
    let at = |sha: &str| {
        event(RowKey::ChecksAt {
            sha: sha.to_string(),
        })
    };

    assert_eq!(pr_named_by(&at("aaa"), &watching(), |_| None), Some(42));
    assert_eq!(pr_named_by(&at("bbb"), &watching(), |_| None), None);
}

#[test]
fn a_pr_for_head_row_names_the_pr_the_inbox_has_cached_for_the_branch() {
    let row = event(RowKey::PrForHead {
        branch: "feat/x".to_string(),
    });

    assert_eq!(pr_named_by(&row, &watching(), |_| Some(42)), Some(42));
    assert_eq!(pr_named_by(&row, &watching(), |_| Some(7)), None);
    assert_eq!(pr_named_by(&row, &watching(), |_| None), None);
}

#[test]
fn a_commits_row_names_no_pr() {
    let row = event(RowKey::PrCommits {
        number: 42,
        head_sha: "aaa".to_string(),
    });

    assert_eq!(pr_named_by(&row, &watching(), |_| None), None);
}

#[test]
fn a_repository_round_trips_through_its_name() {
    let slug = slug_of("acme/app").unwrap();

    assert_eq!(repo_name(&slug), "acme/app");
    assert_eq!(slug_of("acme"), None);
}

const OWNER: &str = "queue-owner";
const OS_USER: &str = "alice";
const REPO: &str = "acme/app";
const PR: u64 = 42;

/// An inbox answering the PRs a test scripts, and delivering the events it announces.
#[derive(Default)]
struct ScriptedInbox {
    prs: Mutex<HashMap<u64, PrDetail>>,
    subscribers: Mutex<Vec<mpsc::UnboundedSender<InboxEvent>>>,
}

impl ScriptedInbox {
    fn says_pr(&self, state: PrState) {
        self.prs.lock().unwrap().insert(PR, a_pr(state));
    }

    fn announces_pr_row(&self) {
        let event = InboxEvent {
            repo: slug_of(REPO).unwrap(),
            kind: EventKind::Pr,
            row: RowKey::Pr { number: PR },
        };
        for subscriber in self.subscribers.lock().unwrap().iter() {
            subscriber.send(event.clone()).expect("a reader listens");
        }
    }
}

fn a_pr(state: PrState) -> PrDetail {
    PrDetail {
        number: PR,
        url: format!("https://github.com/{REPO}/pull/{PR}"),
        title: "Wire it".to_string(),
        body: String::new(),
        state,
        base_branch: "main".to_string(),
        head_branch: "feat/wire".to_string(),
        head_sha: "aaa111".to_string(),
        merge_commit_sha: None,
        mergeable: Some(true),
        mergeable_state: "clean".to_string(),
        additions: 0,
        deletions: 0,
        changed_files: 0,
    }
}

fn cached<T>(value: T) -> Cached<T> {
    Cached {
        value,
        fetched_at_unix_ms: 0,
        etag: None,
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
        self.prs
            .lock()
            .unwrap()
            .get(&number)
            .cloned()
            .map(cached)
            .ok_or(InboxError::NotFound)
    }

    async fn pr_for_head(
        &self,
        _repo: &RepoSlug,
        _branch: &str,
    ) -> Result<Cached<Option<PrDetail>>, InboxError> {
        Err(InboxError::NotFound)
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
        _sha: &str,
    ) -> Result<Cached<Vec<CheckRun>>, InboxError> {
        Ok(cached(Vec::new()))
    }

    async fn conversation(
        &self,
        _repo: &RepoSlug,
        _number: u64,
    ) -> Result<Cached<PrConversation>, InboxError> {
        Ok(cached(PrConversation::default()))
    }

    async fn pr_commits(
        &self,
        _repo: &RepoSlug,
        _number: u64,
        _head_sha: &str,
    ) -> Result<Cached<Vec<PrCommit>>, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn stack(
        &self,
        _repo: &RepoSlug,
        _number: u64,
    ) -> Result<Cached<GithubStack>, InboxError> {
        Err(InboxError::NotFound)
    }

    fn watch_stack(&self, _repo: &RepoSlug, _number: u64, _now_unix_ms: u64) -> StackWatchGuard {
        Box::new(())
    }
}

/// A daemon's queue store on disk, holding one queue whose item `n1` carries PR 42.
struct AStore {
    base: tempfile::TempDir,
}

impl AStore {
    fn with_an_item_carrying_a_pr() -> Self {
        let store = Self {
            base: tempfile::tempdir().unwrap(),
        };
        store
            .queues()
            .create_for_session(OWNER, "project-1", 0)
            .unwrap();
        store
            .queues()
            .update(OWNER, |queue| {
                queue.nodes.push(WorkItem {
                    node_id: "n1".to_string(),
                    pr: Some(AssignedPr {
                        number: PR,
                        url: format!("https://github.com/{REPO}/pull/{PR}"),
                        head_branch: "feat/wire".to_string(),
                    }),
                    ..Default::default()
                })
            })
            .unwrap();
        store
    }

    fn queues(&self) -> SessionWorkQueues {
        SessionWorkQueues::with_fs(self.base.path().join("sessions"), Arc::new(tddy_fs::DiskFs))
    }

    fn queue(&self) -> WorkQueue {
        self.queues().read(OWNER).unwrap().unwrap().queue
    }

    fn signal(&self, key: &str) -> Option<String> {
        self.queue().nodes[0]
            .signals
            .iter()
            .find(|signal| signal.key == key)
            .map(|signal| signal.text.clone())
    }

    /// A daemon's PR sync over this store and `inbox` — what a (re)start builds.
    fn a_daemon_over(&self, inbox: &Arc<ScriptedInbox>) -> Arc<QueuePrHost> {
        let base = self.base.path().to_path_buf();
        let doors = QueueSyncHost::new(
            Arc::new(move |_os_user: &str| Some(base.clone())),
            Arc::new(SharedBus::default()),
            "host-a".to_string(),
        );
        QueuePrHost::new(
            doors,
            Arc::clone(inbox) as Arc<dyn GithubInboxReads>,
            queue_pr_snapshots_over(Arc::clone(inbox) as Arc<dyn GithubInboxReads>),
        )
    }
}

async fn assign_what_the_queue_carries(host: &Arc<QueuePrHost>, store: &AStore) {
    host.for_user(OS_USER)
        .expect("a sync for the user")
        .reconcile(OWNER, &store.queue())
        .await;
}

#[tokio::test]
async fn an_assigned_prs_state_shows_on_its_item_and_an_announced_change_reaches_it() {
    // Given — the item carries an open PR, which the sync has just been told of
    let store = AStore::with_an_item_carrying_a_pr();
    let inbox = Arc::new(ScriptedInbox::default());
    inbox.says_pr(PrState::Open);
    let daemon = store.a_daemon_over(&inbox);
    assign_what_the_queue_carries(&daemon, &store).await;
    assert_eq!(store.signal("pr.state").as_deref(), Some("open"));

    // When — GitHub merges it and the inbox announces the PR's row
    inbox.says_pr(PrState::Merged);
    inbox.announces_pr_row();
    daemon.handle_next_burst().await;

    // Then
    assert_eq!(store.signal("pr.state").as_deref(), Some("merged"));
    assert_eq!(
        store.queue().nodes[0]
            .pr_status
            .as_ref()
            .map(|status| status.phase.as_str()),
        Some("merged")
    );
}

#[tokio::test]
async fn a_pr_assigned_before_a_restart_keeps_syncing_once_its_queue_is_told_of_it_again() {
    // Given — a daemon that synced the PR while it was open, and is gone
    let store = AStore::with_an_item_carrying_a_pr();
    let before = Arc::new(ScriptedInbox::default());
    before.says_pr(PrState::Open);
    let daemon = store.a_daemon_over(&before);
    assign_what_the_queue_carries(&daemon, &store).await;
    drop(daemon);

    // When — the restarted daemon re-arms from the stored queue, and a check fails afterwards
    let after = Arc::new(ScriptedInbox::default());
    after.says_pr(PrState::Draft);
    let restarted = store.a_daemon_over(&after);
    assign_what_the_queue_carries(&restarted, &store).await;
    let caught_up = store.signal("pr.state");
    after.says_pr(PrState::Merged);
    after.announces_pr_row();
    restarted.handle_next_burst().await;

    // Then — the restart caught up with what changed while it was down, and followed the next change
    assert_eq!(caught_up.as_deref(), Some("draft"));
    assert_eq!(store.signal("pr.state").as_deref(), Some("merged"));
}

#[tokio::test]
async fn an_event_for_a_pr_no_item_carries_changes_nothing() {
    // Given — the queue's item carries no PR
    let store = AStore::with_an_item_carrying_a_pr();
    store
        .queues()
        .update(OWNER, |queue| queue.nodes[0].pr = None)
        .unwrap();
    let inbox = Arc::new(ScriptedInbox::default());
    inbox.says_pr(PrState::Open);
    let daemon = store.a_daemon_over(&inbox);
    assign_what_the_queue_carries(&daemon, &store).await;
    let revision = store.queue().revision;

    // When — the inbox announces a PR anyway
    daemon.shared.follow(&[slug_of(REPO).unwrap()]);
    inbox.announces_pr_row();
    daemon.handle_next_burst().await;

    // Then
    assert_eq!(store.queue().revision, revision);
    assert_eq!(store.signal("pr.state"), None);
}
