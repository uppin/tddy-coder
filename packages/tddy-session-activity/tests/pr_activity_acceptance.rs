//! Acceptance: a pull request a session subscribes to becomes that session's own activity when it
//! changes on GitHub — merged, closed, reopened, readied, pushed, its checks settled, reviewed or
//! commented — so an orchestrator can watch (`github_pr`) instead of polling GitHub itself. The
//! watcher never polls: it reads a PR only when the inbox announces the PR changed, and only while
//! someone live subscribes to it.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-github-pr-activity-events.md

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_daemon_kernel_api::api::session_notification::SessionNotificationSource;
use tddy_session_activity::pr_activity::{
    pr_activity_text, pr_changes, ChecksState, PrChange, PrSnapshot, PrSnapshotSource, PrState,
    PrSubscription, PrWatcher, SubscriberLiveness,
};
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_session_activity_rules::pull_requests::PrRepo;

const PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3a";
const ORCHESTRATOR_A: &str = "01a1fdd8-0000-7000-8000-00000000000a";
const ORCHESTRATOR_B: &str = "01a1fdd8-0000-7000-8000-00000000000b";

fn acme_app() -> PrRepo {
    PrRepo {
        owner: "acme".to_string(),
        name: "app".to_string(),
    }
}

/// PR #42, open, pushed at `aaaaaaa1`, checks pending, no reviews or comments.
fn an_open_pr() -> PrSnapshot {
    PrSnapshot {
        number: 42,
        title: "Add login".to_string(),
        state: PrState::Open,
        draft: false,
        head_sha: "aaaaaaa1111".to_string(),
        merge_sha: None,
        checks: Some(ChecksState::Pending),
        reviews: vec![],
        comment_count: 0,
    }
}

// ---- the diff ---------------------------------------------------------------------------------

#[test]
fn a_baseline_snapshot_announces_nothing() {
    assert_eq!(pr_changes(None, &an_open_pr()), vec![]);
}

#[test]
fn an_unchanged_pr_announces_nothing() {
    assert_eq!(pr_changes(Some(&an_open_pr()), &an_open_pr()), vec![]);
}

#[test]
fn a_merge_is_announced_with_its_merge_commit() {
    let merged = PrSnapshot {
        state: PrState::Merged,
        merge_sha: Some("ccccccc3333".to_string()),
        ..an_open_pr()
    };

    assert_eq!(
        pr_changes(Some(&an_open_pr()), &merged),
        vec![PrChange::Merged {
            sha: Some("ccccccc3333".to_string())
        }]
    );
}

#[test]
fn closing_and_reopening_are_announced() {
    let closed = PrSnapshot {
        state: PrState::Closed,
        ..an_open_pr()
    };

    assert_eq!(
        (
            pr_changes(Some(&an_open_pr()), &closed),
            pr_changes(Some(&closed), &an_open_pr())
        ),
        (vec![PrChange::Closed], vec![PrChange::Reopened])
    );
}

#[test]
fn a_draft_turning_ready_and_back_is_announced() {
    let draft = PrSnapshot {
        draft: true,
        ..an_open_pr()
    };

    assert_eq!(
        (
            pr_changes(Some(&draft), &an_open_pr()),
            pr_changes(Some(&an_open_pr()), &draft)
        ),
        (
            vec![PrChange::ReadyForReview],
            vec![PrChange::ConvertedToDraft]
        )
    );
}

#[test]
fn a_push_names_the_old_and_new_heads_short() {
    let pushed = PrSnapshot {
        head_sha: "bbbbbbb2222".to_string(),
        ..an_open_pr()
    };

    assert_eq!(
        pr_changes(Some(&an_open_pr()), &pushed),
        vec![PrChange::HeadPushed {
            from: "aaaaaaa".to_string(),
            to: "bbbbbbb".to_string()
        }]
    );
}

#[test]
fn checks_settling_is_announced_once_as_passed_or_failed() {
    let passed = PrSnapshot {
        checks: Some(ChecksState::Passed),
        ..an_open_pr()
    };
    let failed = PrSnapshot {
        checks: Some(ChecksState::Failed {
            failing: vec!["lint".to_string(), "test".to_string()],
        }),
        ..an_open_pr()
    };

    assert_eq!(
        (
            pr_changes(Some(&an_open_pr()), &passed),
            pr_changes(Some(&an_open_pr()), &failed),
            pr_changes(Some(&passed), &passed),
        ),
        (
            vec![PrChange::ChecksPassed],
            vec![PrChange::ChecksFailed {
                failing: vec!["lint".to_string(), "test".to_string()]
            }],
            vec![],
        )
    );
}

#[test]
fn checks_going_back_to_pending_announce_nothing_but_the_push() {
    let passed = PrSnapshot {
        checks: Some(ChecksState::Passed),
        ..an_open_pr()
    };
    let pushed_and_pending = PrSnapshot {
        head_sha: "bbbbbbb2222".to_string(),
        checks: Some(ChecksState::Pending),
        ..an_open_pr()
    };

    assert_eq!(
        pr_changes(Some(&passed), &pushed_and_pending),
        vec![PrChange::HeadPushed {
            from: "aaaaaaa".to_string(),
            to: "bbbbbbb".to_string()
        }]
    );
}

#[test]
fn each_new_review_and_the_new_comments_are_announced() {
    let reviewed = PrSnapshot {
        reviews: vec![
            ("octocat".to_string(), "CHANGES_REQUESTED".to_string()),
            ("hubot".to_string(), "APPROVED".to_string()),
        ],
        comment_count: 3,
        ..an_open_pr()
    };

    assert_eq!(
        pr_changes(Some(&an_open_pr()), &reviewed),
        vec![
            PrChange::Reviewed {
                author: "octocat".to_string(),
                state: "CHANGES_REQUESTED".to_string()
            },
            PrChange::Reviewed {
                author: "hubot".to_string(),
                state: "APPROVED".to_string()
            },
            PrChange::Commented { count: 3 },
        ]
    );
}

#[test]
fn a_change_is_one_line_naming_the_repo_the_pr_and_what_happened() {
    let failed = PrChange::ChecksFailed {
        failing: vec!["lint".to_string(), "test".to_string()],
    };

    assert_eq!(
        pr_activity_text(&acme_app(), &an_open_pr(), &failed),
        "acme/app#42 (Add login): checks failed: lint, test"
    );
}

// ---- the watcher ------------------------------------------------------------------------------

/// The inbox's cache of PRs: answers the current snapshot, counting reads.
#[derive(Default)]
struct AnInbox {
    prs: Mutex<HashMap<u64, PrSnapshot>>,
    reads: Mutex<usize>,
}

#[async_trait]
impl PrSnapshotSource for AnInbox {
    async fn snapshot(&self, _repo: &PrRepo, number: u64) -> Result<PrSnapshot, String> {
        *self.reads.lock().unwrap() += 1;
        self.prs
            .lock()
            .unwrap()
            .get(&number)
            .cloned()
            .ok_or_else(|| format!("no PR #{number}"))
    }
}

#[derive(Default)]
struct AHost {
    live: Mutex<HashSet<String>>,
}

impl SubscriberLiveness for AHost {
    fn is_live(&self, session_id: &str) -> bool {
        self.live.lock().unwrap().contains(session_id)
    }
}

struct World {
    inbox: Arc<AnInbox>,
    host: Arc<AHost>,
    published: Arc<RecordingSessionNotificationSubscriber>,
    watcher: PrWatcher,
}

fn a_world_with(pr: PrSnapshot) -> World {
    let inbox = Arc::new(AnInbox::default());
    inbox.prs.lock().unwrap().insert(pr.number, pr);
    let host = Arc::new(AHost::default());
    let published = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&published)));
    let watcher = PrWatcher::new(
        Arc::clone(&inbox) as Arc<dyn PrSnapshotSource>,
        Arc::clone(&host) as Arc<dyn SubscriberLiveness>,
        bus,
    );
    World {
        inbox,
        host,
        published,
        watcher,
    }
}

impl World {
    async fn a_live_session_subscribes(&self, session_id: &str, number: u64) {
        self.host
            .live
            .lock()
            .unwrap()
            .insert(session_id.to_string());
        self.watcher
            .subscribe(PrSubscription {
                session_id: session_id.to_string(),
                os_user: "dev".to_string(),
                project_id: PROJECT.to_string(),
                repo: acme_app(),
                number,
            })
            .await
            .expect("the PR can be read");
    }

    fn github_changes(&self, pr: PrSnapshot) {
        self.inbox.prs.lock().unwrap().insert(pr.number, pr);
    }

    fn stops(&self, session_id: &str) {
        self.host.live.lock().unwrap().remove(session_id);
    }

    fn reads(&self) -> usize {
        *self.inbox.reads.lock().unwrap()
    }

    /// The PR activities published, as (session, text).
    fn pr_activities(&self) -> Vec<(String, String)> {
        self.published
            .received()
            .into_iter()
            .filter(|n| n.source == SessionNotificationSource::GithubPr)
            .map(|n| (n.session_id, n.text))
            .collect()
    }
}

#[tokio::test]
async fn a_merged_pr_lands_as_an_activity_of_every_subscriber() {
    // Given two orchestrators subscribed to PR #42
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.a_live_session_subscribes(ORCHESTRATOR_B, 42).await;

    // When it merges and the inbox announces it
    world.github_changes(PrSnapshot {
        state: PrState::Merged,
        merge_sha: Some("ccccccc3333".to_string()),
        ..an_open_pr()
    });
    let published = world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    // Then each orchestrator has it as its own activity
    let line = "acme/app#42 (Add login): merged as ccccccc".to_string();
    assert_eq!(
        (published, world.pr_activities()),
        (
            2,
            vec![
                (ORCHESTRATOR_A.to_string(), line.clone()),
                (ORCHESTRATOR_B.to_string(), line)
            ]
        )
    );
}

#[tokio::test]
async fn subscribers_of_one_pr_share_one_baseline_read() {
    let world = a_world_with(an_open_pr());

    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.a_live_session_subscribes(ORCHESTRATOR_B, 42).await;

    assert_eq!((world.reads(), world.pr_activities()), (1, vec![]));
}

#[tokio::test]
async fn a_pr_nobody_subscribes_to_is_never_read() {
    let world = a_world_with(an_open_pr());

    let published = world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    assert_eq!((published, world.reads()), (0, 0));
}

#[tokio::test]
async fn a_stopped_subscriber_is_dropped_and_its_pr_no_longer_read() {
    // Given one subscriber, which then stops
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.stops(ORCHESTRATOR_A);

    // When the PR changes
    world.github_changes(PrSnapshot {
        state: PrState::Closed,
        ..an_open_pr()
    });
    let published = world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    // Then nothing is read beyond the baseline, nothing published, no repo watched
    assert_eq!(
        (published, world.reads(), world.watcher.watched_repos()),
        (0, 1, vec![])
    );
}

#[tokio::test]
async fn an_unsubscribed_session_hears_no_more() {
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.a_live_session_subscribes(ORCHESTRATOR_B, 42).await;

    world.watcher.unsubscribe(ORCHESTRATOR_B, &acme_app(), 42);
    world.github_changes(PrSnapshot {
        state: PrState::Closed,
        ..an_open_pr()
    });
    world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    assert_eq!(
        world.pr_activities(),
        vec![(
            ORCHESTRATOR_A.to_string(),
            "acme/app#42 (Add login): closed".to_string()
        )]
    );
}

#[tokio::test]
async fn an_announcement_that_changed_nothing_publishes_nothing() {
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;

    let published = world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    assert_eq!((published, world.pr_activities()), (0, vec![]));
}

#[tokio::test]
async fn the_watched_repos_are_those_with_a_live_subscriber() {
    let world = a_world_with(an_open_pr());

    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    let while_subscribed = world.watcher.watched_repos();
    world.watcher.unsubscribe_session(ORCHESTRATOR_A);

    assert_eq!(
        (while_subscribed, world.watcher.watched_repos()),
        (vec![acme_app()], vec![])
    );
}

#[test]
fn a_pr_change_is_its_subscribers_own_activity() {
    assert!(SessionNotificationSource::GithubPr.is_a_sessions_own());
}

#[tokio::test]
async fn a_pr_event_is_activity_that_wakes_nobody() {
    // Given a subscriber to PR #42
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;

    // When it merges and the inbox announces it
    world.github_changes(PrSnapshot {
        state: PrState::Merged,
        merge_sha: Some("ccccccc3333".to_string()),
        ..an_open_pr()
    });
    world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    // Then the PR events it received are all plain activities — the waker takes none of them
    let pr_events = world
        .published
        .received()
        .into_iter()
        .filter(|n| n.source == SessionNotificationSource::GithubPr)
        .collect::<Vec<_>>();
    assert!(!pr_events.is_empty());
    assert!(pr_events.iter().all(|n| n.kind
        == tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind::Activity));
}

// ---- the one-day exclusion (operator decision 1) -----------------------------------------------

#[tokio::test]
async fn a_pr_closed_less_than_a_day_ago_is_still_watched() {
    // Given a subscriber whose PR closes
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.github_changes(PrSnapshot {
        state: PrState::Closed,
        ..an_open_pr()
    });
    world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    // When the day is nearly over and the sweep runs
    world.watcher.sweep(1_000 + 23 * 60 * 60 * 1_000);

    // Then the PR is still watched: its reopen is heard
    world.github_changes(an_open_pr());
    let published = world.watcher.on_pr_changed(&acme_app(), 42, 1_001).await;

    assert_eq!(
        (published, world.watcher.watched_repos()),
        (1, vec![acme_app()])
    );
}

#[tokio::test]
async fn a_pr_settled_more_than_a_day_ago_is_dropped_at_the_sweep() {
    // Given a subscriber whose PR merges
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.github_changes(PrSnapshot {
        state: PrState::Merged,
        merge_sha: Some("ccccccc3333".to_string()),
        ..an_open_pr()
    });
    world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    // When more than a day has passed and the sweep runs
    world.watcher.sweep(1_000 + 24 * 60 * 60 * 1_000 + 1);

    // Then the PR is no longer watched, and no longer read
    let reads_before = world.reads();
    let published = world.watcher.on_pr_changed(&acme_app(), 42, 2_000).await;

    assert_eq!(
        (
            published,
            world.reads() - reads_before,
            world.watcher.watched_repos()
        ),
        (0, 0, vec![])
    );
}

#[tokio::test]
async fn a_pr_reopening_unsets_its_settlement() {
    // Given a subscriber whose PR closes and then reopens
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    world.github_changes(PrSnapshot {
        state: PrState::Closed,
        ..an_open_pr()
    });
    world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;
    world.github_changes(an_open_pr());
    world.watcher.on_pr_changed(&acme_app(), 42, 2_000).await;

    // When more than a day passes from the close — not from the reopen — and the sweep runs
    world.watcher.sweep(1_000 + 24 * 60 * 60 * 1_000 + 1);

    // Then the PR is still watched: the reopen un-settled it
    assert_eq!(world.watcher.watched_repos(), vec![acme_app()]);
}

// ---- the restart rule (operator decision 3) ----------------------------------------------------

#[tokio::test]
async fn after_a_restart_the_first_observation_is_a_fresh_baseline() {
    // Given an inbox holding a PR whose merge happened while the daemon was down
    let world = a_world_with(PrSnapshot {
        state: PrState::Merged,
        merge_sha: Some("ccccccc3333".to_string()),
        ..an_open_pr()
    });

    // When a fresh watcher — one that saw nothing before the restart — subscribes and the inbox
    // announces the row
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;
    let published = world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    // Then nothing is replayed: the first observation is the baseline
    assert_eq!((published, world.pr_activities()), (0, vec![]));
}

// ---- the assignment hook -----------------------------------------------------------------------

#[tokio::test]
async fn a_queue_edit_syncs_the_owners_subscriptions() {
    // Given an inbox holding PR #42 and PR #43, and a subscriber to #42 alone
    let world = a_world_with(an_open_pr());
    world.github_changes(PrSnapshot {
        number: 43,
        title: "Add logout".to_string(),
        head_sha: "ddddddd4444".to_string(),
        ..an_open_pr()
    });
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;

    // When the queue's edit assigns #43 and drops #42
    world
        .watcher
        .sync_session("dev", PROJECT, ORCHESTRATOR_A, &acme_app(), &[43])
        .await;

    // Then the session watches #43 alone: #43's change is heard, #42's is not
    world.github_changes(PrSnapshot {
        number: 43,
        title: "Add logout".to_string(),
        state: PrState::Merged,
        merge_sha: Some("eeeeeee5555".to_string()),
        head_sha: "ddddddd4444".to_string(),
        checks: Some(ChecksState::Pending),
        ..an_open_pr()
    });
    world.watcher.on_pr_changed(&acme_app(), 43, 1_000).await;
    world.watcher.on_pr_changed(&acme_app(), 42, 1_000).await;

    assert_eq!(
        world.pr_activities(),
        vec![(
            ORCHESTRATOR_A.to_string(),
            "acme/app#43 (Add logout): merged as eeeeeee".to_string()
        )]
    );
}

#[tokio::test]
async fn the_watcher_names_its_watched_prs_and_their_heads() {
    // Given a subscriber to PR #42, baselined at head aaaaaaa1
    let world = a_world_with(an_open_pr());
    world.a_live_session_subscribes(ORCHESTRATOR_A, 42).await;

    // Then the wiring can map a checks announcement at that head to the PR
    assert_eq!(
        world.watcher.watched_prs(&acme_app()),
        vec![(42, "aaaaaaa1111".to_string())]
    );
}
