//! `#queue-truth` 9/12: an item can wait on the operator's decision, and the answer is kept on the
//! item and in its PR's `## Decisions`.
//!
//! The queue is a real door over an in-memory store; the PR body is a fake GitHub that can fail.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-operator-decisions.md`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{
    AssignedPr, BadgeTone, QuestionOption, WorkItem, WorkQueue,
};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    AskOperator, DecisionError, PrBodies, QueueActivity, QueueActivitySink, SessionItemRef,
};
use tddy_work_queue::state_sync::{OperatorDecisions, StoreStateSync};

const OWNER: &str = "orchestrator";
const ITEM: &str = "n9";
const PR: u64 = 1705;
const NOW: u64 = 1_798_800_000_000;

struct AGithub {
    body: Mutex<String>,
    failing: AtomicBool,
}

#[async_trait]
impl PrBodies for AGithub {
    async fn body(&self, number: u64) -> Result<String, String> {
        assert_eq!(number, PR);
        if self.failing.load(Ordering::SeqCst) {
            return Err("GitHub answered 502".to_string());
        }
        Ok(self.body.lock().unwrap().clone())
    }
    async fn set_body(&self, number: u64, body: &str) -> Result<(), String> {
        assert_eq!(number, PR);
        if self.failing.load(Ordering::SeqCst) {
            return Err("GitHub answered 502".to_string());
        }
        *self.body.lock().unwrap() = body.to_string();
        Ok(())
    }
}

#[derive(Default)]
struct Activities(Mutex<Vec<QueueActivity>>);

#[async_trait]
impl QueueActivitySink for Activities {
    async fn announce(&self, activity: QueueActivity) {
        self.0.lock().unwrap().push(activity);
    }
}

struct AWorld {
    queues: SessionWorkQueues,
    github: Arc<AGithub>,
    activities: Arc<Activities>,
    decisions: OperatorDecisions,
}

fn an_item_with_a_pr_whose_body_is(body: &str) -> AWorld {
    let fs = mem_fs();
    let queues = SessionWorkQueues::with_fs("/data/sessions", fs.clone());
    queues.create_for_session(OWNER, "project-1", NOW).unwrap();
    queues
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: ITEM.to_string(),
                pr: Some(AssignedPr {
                    number: PR,
                    url: format!("https://github.com/uppin/tddy-coder/pull/{PR}"),
                    head_branch: "feature/queue-truth/operator-decisions".to_string(),
                }),
                ..Default::default()
            })
        })
        .unwrap();
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(|| NOW);
    let activities = Arc::new(Activities::default());
    let github = Arc::new(AGithub {
        body: Mutex::new(body.to_string()),
        failing: AtomicBool::new(false),
    });
    let decisions = OperatorDecisions::new(
        SessionWorkQueues::with_fs("/data/sessions", fs.clone()),
        Arc::new(StoreStateSync::new(
            SessionWorkQueues::with_fs("/data/sessions", fs),
            activities.clone(),
            clock.clone(),
        )),
        github.clone(),
        clock,
    );
    AWorld {
        queues,
        github,
        activities,
        decisions,
    }
}

fn the_item() -> SessionItemRef {
    SessionItemRef {
        queue_owner_session_id: OWNER.to_string(),
        item_id: ITEM.to_string(),
    }
}

fn option(id: &str, label: &str) -> QuestionOption {
    QuestionOption {
        id: id.to_string(),
        label: label.to_string(),
        detail: String::new(),
    }
}

fn which_merge_method() -> AskOperator {
    AskOperator {
        question: "Land the stack with squash or merge commits?".to_string(),
        options: vec![option("squash", "Squash"), option("merge", "Merge commits")],
        recommendation: Some("squash".to_string()),
        rationale: "One commit per PR keeps master bisectable.".to_string(),
        asked_by: OWNER.to_string(),
    }
}

impl AWorld {
    fn queue(&self) -> WorkQueue {
        self.queues.read(OWNER).unwrap().unwrap().queue
    }

    fn item(&self) -> WorkItem {
        self.queue()
            .nodes
            .into_iter()
            .find(|i| i.node_id == ITEM)
            .unwrap()
    }

    fn activities(&self) -> Vec<QueueActivity> {
        self.activities.0.lock().unwrap().clone()
    }

    fn pr_body(&self) -> String {
        self.github.body.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn asking_the_operator_marks_the_item_waiting_with_the_question() {
    // Given
    let world = an_item_with_a_pr_whose_body_is("## Summary\n\nSquash merges.\n");

    // When
    world
        .decisions
        .ask(&the_item(), which_merge_method())
        .await
        .unwrap();

    // Then
    let item = world.item();
    let question = item.operator_question.expect("the question is on the item");
    assert_eq!(question.recommendation.as_deref(), Some("squash"));
    assert_eq!(question.options.len(), 2);
    let waiting = item
        .signals
        .iter()
        .find(|s| s.key == "operator.waiting")
        .expect("the item shows it waits on the operator");
    assert_eq!(waiting.tone, BadgeTone::Warning);
    assert_eq!(world.activities().len(), 1);
}

#[tokio::test]
async fn an_answer_records_the_decision_clears_the_question_and_wakes_the_owner() {
    // Given
    let world = an_item_with_a_pr_whose_body_is("## Summary\n");
    world
        .decisions
        .ask(&the_item(), which_merge_method())
        .await
        .unwrap();

    // When
    let outcome = world
        .decisions
        .answer(&the_item(), "squash", "operator")
        .await
        .unwrap();

    // Then
    assert_eq!(outcome.decision.chosen.id, "squash");
    assert_eq!(outcome.mirrored, Ok(()));
    let item = world.item();
    assert_eq!(item.operator_question, None);
    assert_eq!(item.decisions, vec![outcome.decision.clone()]);
    assert!(item.signals.iter().all(|s| s.key != "operator.waiting"));
    let answered = world.activities().last().cloned().unwrap();
    assert!(answered.wakes_the_owner);
    assert!(answered.text.contains("Squash"), "{}", answered.text);
}

#[tokio::test]
async fn the_decision_is_appended_to_the_prs_decisions_section() {
    for body in [
        "## Summary\n\nSquash merges.\n",
        "## Summary\n\nSquash merges.\n\n## Decisions\n\n- **Earlier.** Kept.\n\n## Tests\n\n- one\n",
    ] {
        // Given
        let world = an_item_with_a_pr_whose_body_is(body);
        world
            .decisions
            .ask(&the_item(), which_merge_method())
            .await
            .unwrap();

        // When
        world
            .decisions
            .answer(&the_item(), "squash", "operator")
            .await
            .unwrap();

        // Then — one Decisions section, holding the answer; everything else as it was
        let after = world.pr_body();
        assert_eq!(after.matches("## Decisions").count(), 1, "{after}");
        assert!(after.contains("Land the stack with squash or merge commits?"), "{after}");
        assert!(after.contains("Squash"), "{after}");
        assert!(after.starts_with("## Summary\n\nSquash merges.\n"), "{after}");
        if body.contains("## Tests") {
            assert!(after.contains("- **Earlier.** Kept."), "{after}");
            assert!(after.trim_end().ends_with("- one"), "the later section stays: {after}");
        }
    }
}

#[tokio::test]
async fn an_answer_naming_no_offered_option_is_refused() {
    // Given
    let world = an_item_with_a_pr_whose_body_is("## Summary\n");
    world
        .decisions
        .ask(&the_item(), which_merge_method())
        .await
        .unwrap();
    let before = world.queue();

    // When
    let refused = world
        .decisions
        .answer(&the_item(), "rebase", "operator")
        .await;

    // Then
    assert!(
        matches!(&refused, Err(DecisionError::Refused(reason)) if reason.contains("rebase")),
        "{refused:?}"
    );
    assert_eq!(world.queue(), before);
}

#[tokio::test]
async fn a_failed_pr_mirror_is_reported_and_kept_for_retry() {
    // Given — GitHub fails while the operator answers
    let world = an_item_with_a_pr_whose_body_is("## Summary\n");
    world
        .decisions
        .ask(&the_item(), which_merge_method())
        .await
        .unwrap();
    world.github.failing.store(true, Ordering::SeqCst);

    // When
    let outcome = world
        .decisions
        .answer(&the_item(), "squash", "operator")
        .await
        .unwrap();

    // Then — recorded, not mirrored, and the reason named
    assert_eq!(outcome.mirrored, Err("GitHub answered 502".to_string()));
    let kept = world.item().decisions;
    assert_eq!(kept.len(), 1);
    assert!(!kept[0].mirrored);
    assert_eq!(kept[0].mirror_error.as_deref(), Some("GitHub answered 502"));

    // And when GitHub answers again, the next write carries it
    world.github.failing.store(false, Ordering::SeqCst);
    world
        .decisions
        .ask(&the_item(), which_merge_method())
        .await
        .unwrap();
    assert!(world.pr_body().contains("## Decisions"));
    assert!(world.item().decisions[0].mirrored);
}
