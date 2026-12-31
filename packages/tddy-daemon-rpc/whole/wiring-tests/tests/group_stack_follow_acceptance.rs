//! Acceptance (`#pr-groups` 4/5): `work_group_sync_stack` re-reads a group's registered GitHub stack
//! and applies what changed — a PR added upstream is adopted at its position, the order follows
//! GitHub's — sets the group's `stack-sync` badge and answers the change; an unchanged stack answers
//! no change and sets no badge.
//!
//! GitHub is a stand-in attached to the daemon whose stack #1100 holds #1096, #1110 and #1097, in that
//! order, while the queue's group still holds only #1096 under #1097.
//!
//! PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-group-stack-follow.md
//! Changeset: docs/dev/1-WIP/2026-12-03-work-item-group-stack-follow.md

#[path = "../../../tests/support/mod.rs"]
mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_as_current_user_with_gh_at, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_core::changeset::{AssignedPr, GroupStack, WorkItem, WorkItemGroup, WorkQueue};
use tddy_core::session_work_queue::SessionWorkQueues;
use tddy_core::work_queue_store::WorkQueueStore;
use tddy_core::WorkflowError;
use tddy_daemon_rpc::exec_tool::work_queue_tools::{WorkQueueGithub, WorkQueueGithubClients};
use tddy_github_api::api::pr_api::{
    CheckRun, GithubPrApi, GithubPrInsightApi, PrDetail, PrFile, PrIssueComment, PrLookupOutcome,
    PrRef, PrReview, PrReviewComment, PrSearchHit, PrSearchQuery, PrState,
};
use tddy_github_api::api::stacks::{GithubStack, GithubStackApi, StackPull};
use tddy_projects::project_storage::{read_projects_on, write_projects_on};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_testing_commons::gh_cli::a_gh_cli;
use tddy_work_queue::port::LocalWorkQueueEngine;

const REPO: &str = "acme/alpha";

// ── GitHub ───────────────────────────────────────────────────────────────────────────────────

/// GitHub serving PRs #1096, #1110 and #1097 (all open) and stack #1100 holding them in that order —
/// or, `unchanged`, holding only #1096 under #1097 as the queue does.
#[derive(Clone, Default)]
struct AutomationsGithub {
    unchanged: bool,
}

fn the_pull(number: u64) -> Option<(&'static str, &'static str)> {
    match number {
        1096 => Some(("feat/automations-1", "sessions report idle/active")),
        1097 => Some(("feat/automations-2", "the automations engine")),
        1110 => Some(("feat/automations-1b", "automation tools")),
        _ => None,
    }
}

fn not_served(what: &str) -> WorkflowError {
    WorkflowError::WriteFailed(format!("the stand-in GitHub serves no {what}"))
}

#[async_trait::async_trait]
impl WorkQueueGithubClients for AutomationsGithub {
    fn client_for(&self, _repo: &str, _token: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.clone())
    }

    fn client_without_credential(&self, _repo: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.clone())
    }

    async fn stack_membership(
        &self,
        _repo_dir: &std::path::Path,
        _branch: &str,
    ) -> Option<Vec<String>> {
        None
    }

    fn stacks_for(&self, _repo: &str, _token: &str) -> Box<dyn GithubStackApi> {
        Box::new(self.clone())
    }
}

impl GithubStackApi for AutomationsGithub {
    fn get_stack(&self, number: u64) -> Result<GithubStack, WorkflowError> {
        if number != 1100 {
            return Err(not_served(&format!("stack #{number}")));
        }
        Ok(GithubStack {
            number: 1100,
            base_ref: "master".to_string(),
            open: true,
            pulls: (if self.unchanged {
                vec![1096, 1097]
            } else {
                vec![1096, 1110, 1097]
            })
            .into_iter()
            .map(|n| StackPull {
                number: n,
                head_branch: the_pull(n).unwrap().0.to_string(),
                head_sha: format!("sha-{n}"),
                url: format!("https://github.com/{REPO}/pull/{n}"),
            })
            .collect(),
        })
    }

    fn stack_of_pr(&self, pull_number: u64) -> Result<Option<GithubStack>, WorkflowError> {
        match pull_number {
            1096 | 1097 | 1110 => self.get_stack(1100).map(Some),
            _ => Ok(None),
        }
    }
}

impl GithubPrApi for AutomationsGithub {
    fn get_open_pr(&self, _head_branch: &str) -> Result<Option<PrRef>, WorkflowError> {
        Ok(None)
    }
    fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
        PrLookupOutcome::NotFound
    }
    fn merge_pr(&self, _number: u64) -> Result<String, WorkflowError> {
        Err(not_served("merge"))
    }
    fn patch_pr_base(&self, _number: u64, _new_base: &str) -> Result<(), WorkflowError> {
        Err(not_served("repoint"))
    }
    fn create_pr(&self, _: &str, _: &str, _: &str, _: &str) -> Result<u64, WorkflowError> {
        Err(not_served("PR creation"))
    }
    fn disable_auto_merge(&self, _number: u64) -> Result<(), WorkflowError> {
        Err(not_served("auto-merge"))
    }
    fn close_pr(&self, _number: u64) -> Result<(), WorkflowError> {
        Err(not_served("close"))
    }
}

impl GithubPrInsightApi for AutomationsGithub {
    fn get_pr(&self, number: u64) -> Result<PrDetail, WorkflowError> {
        let (head, title) = the_pull(number).ok_or_else(|| not_served(&format!("PR #{number}")))?;
        Ok(PrDetail {
            number,
            url: format!("https://github.com/{REPO}/pull/{number}"),
            title: title.to_string(),
            body: String::new(),
            state: PrState::Open,
            base_branch: "master".to_string(),
            head_branch: head.to_string(),
            head_sha: format!("sha-{number}"),
            merge_commit_sha: None,
            mergeable: Some(true),
            mergeable_state: "clean".to_string(),
            additions: 1,
            deletions: 0,
            changed_files: 1,
        })
    }
    fn list_pr_files(&self, _number: u64) -> Result<Vec<PrFile>, WorkflowError> {
        Err(not_served("file list"))
    }
    fn list_check_runs(&self, _head_sha: &str) -> Result<Vec<CheckRun>, WorkflowError> {
        Err(not_served("check runs"))
    }
    fn list_reviews(&self, _number: u64) -> Result<Vec<PrReview>, WorkflowError> {
        Err(not_served("reviews"))
    }
    fn list_review_comments(&self, _number: u64) -> Result<Vec<PrReviewComment>, WorkflowError> {
        Err(not_served("review comments"))
    }
    fn list_issue_comments(&self, _number: u64) -> Result<Vec<PrIssueComment>, WorkflowError> {
        Err(not_served("conversation"))
    }
    fn search_prs(&self, _query: &PrSearchQuery) -> Result<Vec<PrSearchHit>, WorkflowError> {
        Err(not_served("search"))
    }
    fn patch_pr_title_body(
        &self,
        _number: u64,
        _title: Option<&str>,
        _body: Option<&str>,
    ) -> Result<(), WorkflowError> {
        Err(not_served("title edits"))
    }
}

// ── the world ────────────────────────────────────────────────────────────────────────────────

/// One host, the stand-in GitHub attached, and an orchestrator session that owns a queue whose
/// items are `items`.
struct World {
    host: Host,
    orchestrator: String,
    _gh: tempfile::TempDir,
}

async fn a_world_whose_queue_holds(items: Vec<WorkItem>, github: AutomationsGithub) -> World {
    let gh_dir = tempfile::tempdir().unwrap();
    let gh = a_gh_cli(gh_dir.path())
        .logged_in_as("acme-bot", 7)
        .with_token("gho_the_projects_account")
        .build();
    let peers = Arc::new(InProcessPeers::default());
    let host = a_host_as_current_user_with_gh_at(HOST_A, &peers, &gh);
    let projects_dir = host.sessions.path().join("projects");
    let rows = read_projects_on(&tddy_fs_testing::DiskFs, &projects_dir)
        .unwrap()
        .into_iter()
        .map(|mut row| {
            if row.project_id == THIS_PROJECT {
                row.git_url = format!("https://github.com/{REPO}.git");
                row.local_gh = true;
            }
            row
        })
        .collect::<Vec<_>>();
    write_projects_on(&tddy_fs_testing::DiskFs, &projects_dir, &rows).unwrap();
    host.daemon.handlers().attach_stack_github(Arc::new(github));
    host.daemon
        .handlers()
        .attach_work_queue_engine(Arc::new(LocalWorkQueueEngine));
    let orchestrator = a_workspace_in(&host.daemon, THIS_PROJECT).await;
    let queues = SessionWorkQueues::with_fs(
        host.sessions.path().join("sessions"),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    );
    queues
        .create_for_session(&orchestrator, THIS_PROJECT, 0)
        .expect("the orchestrator gets its queue");
    queues
        .update(&orchestrator, |queue| {
            *queue = WorkQueue {
                version: 1,
                nodes: items,
                ..Default::default()
            }
        })
        .expect("the queue is filled");
    World {
        host,
        orchestrator,
        _gh: gh_dir,
    }
}

impl World {
    async fn answer_to(&self, tool: &str, args: Value) -> Value {
        let answer = self
            .host
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.orchestrator.clone(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .unwrap_or_else(|status| panic!("{tool} must be served: {status:?}"))
            .into_inner();
        assert!(!answer.is_error, "{tool} failed: {}", answer.error_message);
        serde_json::from_str(&answer.result_json).expect("the answer is JSON")
    }

    fn queue(&self) -> WorkQueue {
        WorkQueueStore::with_fs(
            self.host.sessions.path(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )
        .read(THIS_PROJECT, &self.orchestrator)
        .unwrap()
        .stack
    }
}

fn an_item(id: &str, title: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: title.to_string(),
        ..WorkItem::default()
    }
}

// ── tests ────────────────────────────────────────────────────────────────────────────────────

fn an_item_on_pr(id: &str, number: u64, member_of: Option<&str>) -> WorkItem {
    let (head, title) = the_pull(number).expect("a served PR");
    WorkItem {
        branch: Some(head.to_string()),
        member_of: member_of.map(str::to_string),
        pr: Some(AssignedPr {
            number,
            url: format!("https://github.com/{REPO}/pull/{number}"),
            head_branch: head.to_string(),
        }),
        ..an_item(id, title)
    }
}

/// `g1` groups stack #1100 as n1 (#1096) under n2 (#1097).
fn the_grouped_stack() -> Vec<WorkItem> {
    vec![
        an_item_on_pr("n1", 1096, Some("g1")),
        an_item_on_pr("n2", 1097, Some("g1")),
        WorkItem {
            group: Some(WorkItemGroup {
                stacks: vec![GroupStack {
                    number: Some(1100),
                    members: vec!["n1".to_string(), "n2".to_string()],
                }],
                free: vec![],
            }),
            ..an_item("g1", "#automations")
        },
    ]
}

#[tokio::test]
async fn work_group_sync_stack_applies_a_pending_change_and_returns_the_report() {
    // Given — upstream, #1110 joined stack #1100 between #1096 and #1097
    let world = a_world_whose_queue_holds(the_grouped_stack(), AutomationsGithub::default()).await;

    // When
    let answer = world
        .answer_to("work_group_sync_stack", json!({ "group_id": "g1" }))
        .await;

    // Then — #1110 is adopted in the middle, the change is answered, and the badge names it
    let queue = world.queue();
    let adopted = queue
        .nodes
        .iter()
        .find(|item| item.pr.as_ref().is_some_and(|pr| pr.number == 1110))
        .expect("#1110 was adopted")
        .node_id
        .clone();
    let group = queue.node("g1").expect("the group");
    assert_eq!(
        (
            group.group.as_ref().expect("a group").stacks[0]
                .members
                .clone(),
            answer["changes"].clone(),
            group
                .badges
                .iter()
                .find(|badge| badge.key == "stack-sync")
                .map(|badge| badge.text.clone()),
        ),
        (
            vec!["n1".to_string(), adopted, "n2".to_string()],
            json!([{ "stack_number": 1100, "added": [1110], "removed": [], "reordered": false, "gone": false }]),
            Some("stack #1100: +#1110".to_string()),
        )
    );
}

#[tokio::test]
async fn an_unchanged_stack_answers_no_change_and_sets_no_badge() {
    // Given — GitHub's stack #1100 is what the group holds
    let world =
        a_world_whose_queue_holds(the_grouped_stack(), AutomationsGithub { unchanged: true }).await;

    // When
    let answer = world
        .answer_to("work_group_sync_stack", json!({ "group_id": "g1" }))
        .await;

    // Then
    let group = world.queue().node("g1").cloned().expect("the group");
    assert_eq!(
        (answer["changes"].clone(), group.badges.len()),
        (json!([]), 0)
    );
}
