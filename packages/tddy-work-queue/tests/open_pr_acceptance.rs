//! `#queue-truth` 3/12: opening a pull request through the queue assigns it to its item.
//!
//! The queue is held in memory behind [`WorkQueueHome`]; GitHub is a recording fake, so what was
//! *not* sent is asserted as precisely as what was.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-open-pr.md`.

use std::sync::Mutex;

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_github_api::api::pr_api::{GithubPrApi, PrLookupOutcome, PrRef};
use tddy_session_store_api::api::error::WorkflowError;
use tddy_work_queue::item_ops::open_pr::{open_item_pr, OpenPrInput};
use tddy_work_queue::item_ops::WorkQueueHome;

const REPO: &str = "acme/repo";
const TRUNK: &str = "master";
const OPENED: u64 = 1234;

// ── the world ────────────────────────────────────────────────────────────────────────────────

struct AQueue(Mutex<WorkQueue>);

impl WorkQueueHome for AQueue {
    fn read_stack(&self) -> Result<Option<WorkQueue>, WorkflowError> {
        Ok(Some(self.0.lock().unwrap().clone()))
    }

    fn update_stack<F: FnOnce(&mut WorkQueue)>(&self, f: F) -> Result<(), WorkflowError> {
        f(&mut self.0.lock().unwrap());
        Ok(())
    }
}

impl AQueue {
    fn of(items: Vec<WorkItem>) -> Self {
        Self(Mutex::new(WorkQueue {
            version: 1,
            nodes: items,
            ..Default::default()
        }))
    }

    fn item(&self, item_id: &str) -> WorkItem {
        self.0.lock().unwrap().node(item_id).unwrap().clone()
    }
}

/// `(draft, head, base, title, body)` of one PR opened.
type OpenedPr = (bool, String, String, String, String);

/// Every PR opened.
#[derive(Default)]
struct ARecordingGithub(Mutex<Vec<OpenedPr>>);

impl ARecordingGithub {
    fn opened(&self) -> Vec<OpenedPr> {
        self.0.lock().unwrap().clone()
    }

    fn open(&self, draft: bool, head: &str, base: &str, title: &str, body: &str) -> u64 {
        self.0.lock().unwrap().push((
            draft,
            head.to_string(),
            base.to_string(),
            title.to_string(),
            body.to_string(),
        ));
        OPENED
    }
}

impl GithubPrApi for ARecordingGithub {
    fn get_open_pr(&self, _head_branch: &str) -> Result<Option<PrRef>, WorkflowError> {
        Ok(None)
    }
    fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
        PrLookupOutcome::NotFound
    }
    fn merge_pr(&self, _number: u64) -> Result<String, WorkflowError> {
        unreachable!("opening a PR merges nothing")
    }
    fn patch_pr_base(&self, _number: u64, _new_base: &str) -> Result<(), WorkflowError> {
        unreachable!("opening a PR retargets nothing")
    }
    fn create_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, WorkflowError> {
        Ok(self.open(false, head, base, title, body))
    }
    fn create_draft_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, WorkflowError> {
        Ok(self.open(true, head, base, title, body))
    }
    fn disable_auto_merge(&self, _number: u64) -> Result<(), WorkflowError> {
        Ok(())
    }
    fn close_pr(&self, _number: u64) -> Result<(), WorkflowError> {
        Ok(())
    }
}

fn an_item(id: &str, branch: Option<&str>, parents: &[&str]) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("{id}: the title"),
        description: format!("{id}: the description"),
        branch: branch.map(str::to_string),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    }
}

fn opening(item_id: &str) -> OpenPrInput<'_> {
    OpenPrInput {
        item_id,
        base: None,
        title: None,
        body: None,
        draft: true,
        trunk: TRUNK,
        repo: REPO,
    }
}

// ── the tests ────────────────────────────────────────────────────────────────────────────────

#[test]
fn opening_an_items_pr_assigns_it_to_the_item() {
    // Given — n2 sits on n1
    let queue = AQueue::of(vec![
        an_item("n1", Some("feature/one"), &[]),
        an_item("n2", Some("feature/two"), &["n1"]),
    ]);
    let github = ARecordingGithub::default();

    // When
    let assigned = open_item_pr(&queue, &opening("n2"), &github);

    // Then — opened as a draft from the item's branch onto its line parent's, with the item's words
    let expected = AssignedPr {
        number: OPENED,
        url: format!("https://github.com/{REPO}/pull/{OPENED}"),
        head_branch: "feature/two".to_string(),
    };
    assert_eq!(assigned, Ok(expected.clone()));
    assert_eq!(
        github.opened(),
        vec![(
            true,
            "feature/two".to_string(),
            "feature/one".to_string(),
            "n2: the title".to_string(),
            "n2: the description".to_string()
        )]
    );
    assert_eq!(queue.item("n2").pr, Some(expected));
}

#[test]
fn a_root_items_pr_is_based_on_the_trunk() {
    let queue = AQueue::of(vec![an_item("n1", Some("feature/one"), &[])]);
    let github = ARecordingGithub::default();

    open_item_pr(&queue, &opening("n1"), &github).unwrap();

    assert_eq!(github.opened()[0].2, TRUNK);
}

#[test]
fn the_caller_may_name_the_base_title_body_and_a_ready_pr() {
    let queue = AQueue::of(vec![an_item("n1", Some("feature/one"), &[])]);
    let github = ARecordingGithub::default();

    open_item_pr(
        &queue,
        &OpenPrInput {
            base: Some("release/1"),
            title: Some("fix: the title given"),
            body: Some("the body given"),
            draft: false,
            ..opening("n1")
        },
        &github,
    )
    .unwrap();

    assert_eq!(
        github.opened(),
        vec![(
            false,
            "feature/one".to_string(),
            "release/1".to_string(),
            "fix: the title given".to_string(),
            "the body given".to_string()
        )]
    );
}

#[test]
fn an_item_that_already_has_a_pr_is_refused_before_github_is_called() {
    // Given
    let mut item = an_item("n1", Some("feature/one"), &[]);
    item.pr = Some(AssignedPr {
        number: 77,
        url: format!("https://github.com/{REPO}/pull/77"),
        head_branch: "feature/one".to_string(),
    });
    let queue = AQueue::of(vec![item]);
    let github = ARecordingGithub::default();

    // When
    let refused = open_item_pr(&queue, &opening("n1"), &github);

    // Then
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("#77")),
        "the refusal names the assigned PR: {refused:?}"
    );
    assert!(github.opened().is_empty(), "nothing was opened");
}

#[test]
fn an_item_without_a_pushed_branch_is_refused_naming_the_push() {
    // Given
    let queue = AQueue::of(vec![an_item("n1", None, &[])]);
    let github = ARecordingGithub::default();
    let before = queue.item("n1");

    // When
    let refused = open_item_pr(&queue, &opening("n1"), &github);

    // Then
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("push")),
        "the refusal names the push to make: {refused:?}"
    );
    assert!(github.opened().is_empty());
    assert_eq!(queue.item("n1"), before, "nothing written");
}
