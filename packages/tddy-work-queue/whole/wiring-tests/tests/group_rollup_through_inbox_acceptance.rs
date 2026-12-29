//! A group's roll-up on the queue's status view (`#pr-groups` 1/5): the status stream and
//! `work_queue_status` read each member's PR and checks through the inbox, as for any item, and fold
//! them into the group's `WorkItemStatus.group`. A multi-PR effort tracked as one group shows its CI.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_github_api::api::conditional::{ConditionalAnswer, ConditionalRead, GithubReadError};
use tddy_github_inbox::{paths, GithubInbox, InboxError, RepoReaders, RepoSlug};
use tddy_service_interface::proto::work_queue::{GroupAttentionView, GroupRollupView};
use tddy_work_queue::inbox_reads::work_queue_status_view;
use tddy_work_queue::item_ops::groups::{add_member, create_group, MemberPlacement};

fn the_repo() -> RepoSlug {
    RepoSlug {
        owner: "acme".to_string(),
        name: "app".to_string(),
    }
}

/// A GitHub that answers each scripted path with one body, every time.
#[derive(Default)]
struct AScriptedGithub {
    answers: Mutex<HashMap<String, String>>,
}

impl AScriptedGithub {
    fn answering(self, path: String, body: impl Into<String>) -> Self {
        self.answers.lock().unwrap().insert(path, body.into());
        self
    }

    /// PR `number` on `head` (head commit `sha-<number>`), `state` open or merged, with `checks`
    /// at its head as `(name, conclusion)` — `None` for a run still in progress.
    fn with_pr(
        self,
        number: u64,
        head: &str,
        merged: bool,
        checks: &[(&str, Option<&str>)],
    ) -> Self {
        let repo = the_repo();
        let state = if merged { "closed" } else { "open" };
        let merged_at = if merged {
            r#""2026-12-02T10:00:00Z""#
        } else {
            "null"
        };
        let pull = format!(
            r#"{{"number":{number},"html_url":"https://github.com/acme/app/pull/{number}","title":"PR {number}","body":"","state":"{state}","merged_at":{merged_at},"draft":false,"base":{{"ref":"master"}},"head":{{"ref":"{head}","sha":"sha-{number}"}},"mergeable":true,"mergeable_state":"clean","additions":1,"deletions":0,"changed_files":1}}"#
        );
        let runs: Vec<String> = checks
            .iter()
            .enumerate()
            .map(|(id, (name, conclusion))| match conclusion {
                Some(conclusion) => format!(
                    r#"{{"id":{id},"name":"{name}","status":"completed","conclusion":"{conclusion}","started_at":null,"completed_at":null,"details_url":""}}"#
                ),
                None => format!(
                    r#"{{"id":{id},"name":"{name}","status":"in_progress","conclusion":null,"started_at":null,"completed_at":null,"details_url":""}}"#
                ),
            })
            .collect();
        self.answering(paths::pull(&repo, number), pull.clone())
            .answering(paths::pulls_for_head(&repo, head), format!("[{pull}]"))
            .answering(
                paths::check_runs(&repo, &format!("sha-{number}")),
                format!(
                    r#"{{"total_count":{},"check_runs":[{}]}}"#,
                    runs.len(),
                    runs.join(",")
                ),
            )
    }
}

#[async_trait]
impl ConditionalRead for AScriptedGithub {
    async fn get(
        &self,
        path: &str,
        _if_none_match: Option<&str>,
    ) -> Result<ConditionalAnswer, GithubReadError> {
        let body = self
            .answers
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .unwrap_or_else(|| panic!("unscripted request to {path}"));
        Ok(ConditionalAnswer::Modified {
            body,
            etag: Some(format!("etag-{path}")),
            poll_interval_ms: Some(60_000),
            rate_limit: None,
        })
    }
}

struct ReadsThrough(Arc<AScriptedGithub>);

impl RepoReaders for ReadsThrough {
    fn reader_for(&self, _repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError> {
        Ok(self.0.clone())
    }
}

fn an_inbox_over(github: AScriptedGithub) -> GithubInbox {
    GithubInbox::new(Arc::new(ReadsThrough(Arc::new(github))))
}

fn an_item_on_pr(id: &str, number: u64, head: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("PR {number}"),
        branch: Some(head.to_string()),
        pr: Some(AssignedPr {
            number,
            url: format!("https://github.com/acme/app/pull/{number}"),
            head_branch: head.to_string(),
        }),
        ..WorkItem::default()
    }
}

/// The `#automations` effort as one group: #1096 (merged) under #1097 under #1098 in a stack, and
/// #1099 free. Returns the queue and the group's id.
fn the_automations_effort_as_a_group() -> (WorkQueue, String) {
    let mut queue = WorkQueue {
        version: 1,
        nodes: vec![
            an_item_on_pr("n1", 1096, "feat/automations-1"),
            an_item_on_pr("n2", 1097, "feat/automations-2"),
            an_item_on_pr("n3", 1098, "feat/automations-3"),
            an_item_on_pr("n4", 1099, "feat/automations-4"),
        ],
        ..Default::default()
    };
    let group = create_group(&mut queue, "#automations", "");
    add_member(
        &mut queue,
        &group,
        "n1",
        MemberPlacement::NewStack { number: Some(1100) },
    )
    .expect("n1 starts the stack");
    for member in ["n2", "n3"] {
        add_member(
            &mut queue,
            &group,
            member,
            MemberPlacement::Stack {
                index: 0,
                position: None,
            },
        )
        .expect("stacked");
    }
    add_member(
        &mut queue,
        &group,
        "n4",
        MemberPlacement::Free { position: None },
    )
    .expect("n4 is free");
    (queue, group)
}

fn github_for_the_automations_effort() -> AScriptedGithub {
    AScriptedGithub::default()
        .with_pr(
            1096,
            "feat/automations-1",
            true,
            &[("build", Some("success"))],
        )
        .with_pr(
            1097,
            "feat/automations-2",
            false,
            &[("build", Some("success")), ("test", Some("failure"))],
        )
        .with_pr(1098, "feat/automations-3", false, &[("build", None)])
        .with_pr(
            1099,
            "feat/automations-4",
            false,
            &[("build", Some("success"))],
        )
}

#[tokio::test]
async fn the_status_view_carries_each_groups_rollup_with_checks_summed_over_member_heads() {
    // Given
    let (queue, group) = the_automations_effort_as_a_group();
    let inbox = an_inbox_over(github_for_the_automations_effort());

    // When
    let view = work_queue_status_view(&inbox, &the_repo(), &queue).await;

    // Then
    let group_status = view
        .items
        .iter()
        .find(|item| item.item_id == group)
        .expect("the group has a status row");
    assert_eq!(
        group_status.group,
        Some(GroupRollupView {
            phase: "open".to_string(),
            member_count: 4,
            merged: 1,
            open: 3,
            planned: 0,
            closed: 0,
            checks_running: 1,
            checks_failed: 1,
            checks_succeeded: 3,
            attention: vec![GroupAttentionView {
                item_id: "n2".to_string(),
                reason: "checks-failed".to_string(),
            }],
        })
    );
}

#[tokio::test]
async fn a_multi_pr_effort_tracked_as_a_group_shows_its_ci() {
    // Given — before groups, an item for #1096–#1099 with no PR of its own read no checks at all
    let (queue, group) = the_automations_effort_as_a_group();
    let inbox = an_inbox_over(github_for_the_automations_effort());

    // When
    let view = work_queue_status_view(&inbox, &the_repo(), &queue).await;

    // Then — the group reads CI, and each member still has its own row with its own checks
    let rollup = view
        .items
        .iter()
        .find(|item| item.item_id == group)
        .and_then(|item| item.group.clone())
        .expect("the group rolls up");
    let member_rows: Vec<(String, bool)> = view
        .items
        .iter()
        .filter(|item| item.item_id != group)
        .map(|item| (item.item_id.clone(), item.has_checks))
        .collect();
    assert_eq!(
        (
            rollup.checks_running + rollup.checks_failed + rollup.checks_succeeded,
            member_rows
        ),
        (
            5,
            vec![
                ("n1".to_string(), true),
                ("n2".to_string(), true),
                ("n3".to_string(), true),
                ("n4".to_string(), true)
            ]
        )
    );
}

#[tokio::test]
async fn a_plain_item_has_no_rollup() {
    // Given
    let (queue, _group) = the_automations_effort_as_a_group();
    let inbox = an_inbox_over(github_for_the_automations_effort());

    // When
    let view = work_queue_status_view(&inbox, &the_repo(), &queue).await;

    // Then
    let n1 = view
        .items
        .iter()
        .find(|item| item.item_id == "n1")
        .expect("n1's row");
    assert_eq!(n1.group, None);
}
