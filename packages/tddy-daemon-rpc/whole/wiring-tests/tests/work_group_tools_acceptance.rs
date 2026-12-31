//! Acceptance: the work item group tools (`#pr-groups` 1/5) on the daemon. An orchestrator groups a
//! registered GitHub stack by its number (its PRs adopted bottom first, an item already holding one
//! reused) and reads the group's roll-up beside its members, in group order.
//!
//! GitHub is a stand-in attached to the daemon (`RpcHandlers::attach_stack_github`) that serves two
//! PRs and one stack; the project is a Local gh one. The queue is read back through the real store.
//!
//! PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-groups.md
//! Changeset: docs/dev/1-WIP/2026-12-03-work-item-groups-core.md

#[path = "../../../tests/support/mod.rs"]
mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_as_current_user_with_gh_at, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_core::changeset::{AssignedPr, WorkItem, WorkQueue};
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

/// GitHub serving PRs #1096 (`feat/automations-1`) and #1097 (`feat/automations-2`), both open,
/// and stack #1100 holding them bottom first.
#[derive(Clone, Default)]
struct AutomationsGithub;

fn the_pull(number: u64) -> Option<(&'static str, &'static str)> {
    match number {
        1096 => Some(("feat/automations-1", "sessions report idle/active")),
        1097 => Some(("feat/automations-2", "the automations engine")),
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
            pulls: [1096, 1097]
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
            1096 | 1097 => self.get_stack(1100).map(Some),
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

async fn a_world_whose_queue_holds(items: Vec<WorkItem>) -> World {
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
    host.daemon
        .handlers()
        .attach_stack_github(Arc::new(AutomationsGithub));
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

/// An item already holding PR #1096.
fn the_idle_events_item() -> WorkItem {
    WorkItem {
        branch: Some("feat/automations-1".to_string()),
        pr: Some(AssignedPr {
            number: 1096,
            url: format!("https://github.com/{REPO}/pull/1096"),
            head_branch: "feat/automations-1".to_string(),
        }),
        ..an_item("n1", "sessions report idle/active")
    }
}

// ── tests ────────────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn work_group_create_from_a_stack_number_adopts_its_prs_bottom_first() {
    // Given — n1 already holds #1096; #1097 is in no item yet
    let world = a_world_whose_queue_holds(vec![the_idle_events_item()]).await;

    // When the orchestrator groups stack #1100
    let created = world
        .answer_to(
            "work_group_create",
            json!({ "title": "#automations", "stack_numbers": [1100] }),
        )
        .await;

    // Then the group holds one stack numbered 1100: n1 reused, #1097 adopted above it
    let group_id = created["group_id"]
        .as_str()
        .expect("a group_id")
        .to_string();
    let queue = world.queue();
    let group = queue.node(&group_id).expect("the group is stored");
    let stack = &group.group.as_ref().expect("a group").stacks[0];
    let adopted = queue
        .nodes
        .iter()
        .find(|item| item.pr.as_ref().is_some_and(|pr| pr.number == 1097))
        .expect("#1097 was adopted as an item");
    assert_eq!(
        (
            stack.number,
            stack.members.clone(),
            adopted.member_of.clone(),
            queue.node("n1").and_then(|n| n.member_of.clone())
        ),
        (
            Some(1100),
            vec!["n1".to_string(), adopted.node_id.clone()],
            Some(group_id.clone()),
            Some(group_id)
        )
    );
}

#[tokio::test]
async fn work_group_status_returns_the_rollup_and_members_in_group_order() {
    // Given — three planned items; n3 and n1 are stacked (n3 at the bottom), n2 is free
    let world = a_world_whose_queue_holds(vec![
        an_item("n1", "one"),
        an_item("n2", "two"),
        an_item("n3", "three"),
    ])
    .await;
    let created = world
        .answer_to("work_group_create", json!({ "title": "an effort" }))
        .await;
    let group_id = created["group_id"]
        .as_str()
        .expect("a group_id")
        .to_string();
    for (item, into) in [
        ("n3", json!("new_stack")),
        ("n1", json!(0)),
        ("n2", json!("free")),
    ] {
        world
            .answer_to(
                "work_group_add_member",
                json!({ "group_id": group_id, "item_id": item, "into": into }),
            )
            .await;
    }

    // When
    let status = world
        .answer_to("work_group_status", json!({ "group_id": group_id }))
        .await;

    // Then
    let members: Vec<&str> = status["members"]
        .as_array()
        .expect("members")
        .iter()
        .map(|m| m["item_id"].as_str().expect("an item_id"))
        .collect();
    assert_eq!(
        (
            status["rollup"]["phase"].clone(),
            status["rollup"]["member_count"].clone(),
            members
        ),
        (json!("planned"), json!(3), vec!["n3", "n1", "n2"])
    );
}
