//! Acceptance: a group's one session on the daemon (`#pr-groups` 5/5). `work_group_spawn_session`
//! — the queue owner's — starts the group's session on its first unmerged member's branch through
//! the daemon's start path and records it as the group's session, refusing a group with a live
//! session, with no unmerged member, or whose first member's worktree a live member session holds.
//! `work_group_member_worktree` — the session the group records alone — answers a member's
//! existing worktree or creates one behind the holder check and the free-space gate.
//!
//! The start is a recording double attached to the daemon
//! (`RpcHandlers::attach_group_session_start`): it records the `StartSessionArgs` and answers the
//! session the test names, so the legs are exercised without starting a real agent. The free space
//! is a fixed reading attached the same way (`RpcHandlers::attach_worktree_free_space`). The
//! project's repository is the real one the harness registers, so the worktrees are real
//! `git worktree`s read back through `git`.
//!
//! PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-group-session.md
//! Changeset: docs/dev/1-WIP/2026-12-03-work-item-group-session.md

mod support;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_as_current_user, a_workspace_in, git, git_stdout, Host, InProcessPeers, HOST_A,
    THIS_PROJECT,
};
use tddy_core::changeset::{GroupStack, WorkItem, WorkItemGroup, WorkQueue};
use tddy_core::session_work_queue::SessionWorkQueues;
use tddy_core::work_queue_store::WorkQueueStore;
use tddy_daemon_rpc::exec_tool::{GroupSessionStarts, WorktreeFreeSpace};
use tddy_projects::project_storage::read_projects;
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_tool_engine::start_ledger::{StartHandle, StartLedgerRecord, StartState};
use tddy_tool_engine::start_session_args::StartSessionArgs;

/// The session the recorded start answers with: the one the group then records.
const THE_GROUP_SESSION: &str = "group-session";
/// A disk with room for worktrees, as the tests that create one read it.
const ROOMY_DISK_FREE: u64 = 100 * 1024 * 1024 * 1024;
/// A disk one GiB under the daemon's low-space floor: a worktree needs more than the floor allows.
const LOW_DISK_FREE: u64 = 24 * 1024 * 1024 * 1024;

// ── the recorded start ───────────────────────────────────────────────────────────────────────

/// The start the spawn leg asks: a double that records the `StartSessionArgs` and answers
/// [`THE_GROUP_SESSION`] as the started session.
#[derive(Default)]
struct ARecordedStart {
    started: Mutex<Vec<StartSessionArgs>>,
}

impl ARecordedStart {
    /// The `StartSessionArgs` the spawn leg asked, oldest first.
    fn recorded(&self) -> Vec<StartSessionArgs> {
        self.started.lock().unwrap().clone()
    }
}

#[async_trait]
impl GroupSessionStarts for ARecordedStart {
    async fn start_session(
        &self,
        _project_id: &str,
        _home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        self.started.lock().unwrap().push(args);
        Ok(StartHandle {
            start_id: "start-1".to_string(),
            task_id: "task-1".to_string(),
            daemon_instance_id: HOST_A.to_string(),
        })
    }

    async fn get_session_start(
        &self,
        _home_session_id: &str,
        _start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord> {
        Ok(StartLedgerRecord {
            start_id: "start-1".to_string(),
            task_id: "task-1".to_string(),
            daemon_instance_id: HOST_A.to_string(),
            state: StartState::Succeeded,
            step: None,
            clone_progress: None,
            session_id: Some(THE_GROUP_SESSION.to_string()),
            branch: None,
            worktree: None,
            error: None,
            updated_at_unix_ms: 0,
            display_name: None,
            remote_calls: Vec::new(),
            in_flight_remote_calls: Vec::new(),
            base_commit: None,
            base_behind: None,
        })
    }
}

/// The free space the member-worktree leg reads: the fixed reading the test pins.
struct FixedFreeSpace {
    free_bytes: u64,
}

impl WorktreeFreeSpace for FixedFreeSpace {
    fn free_bytes(&self, _path: &Path) -> Option<u64> {
        Some(self.free_bytes)
    }
}

// ── the world ────────────────────────────────────────────────────────────────────────────────

/// One host, an orchestrator session owning a queue, and the project's real repository the
/// worktrees hang off. The start is the recording double; the free space is the fixed reading.
struct World {
    host: Host,
    owner: String,
    group_id: String,
    repo: PathBuf,
    starts: Arc<ARecordedStart>,
}

async fn a_world_with_free_space(free_bytes: u64) -> World {
    let peers = Arc::new(InProcessPeers::default());
    let host = a_host_as_current_user(HOST_A, &peers);
    let starts = Arc::new(ARecordedStart::default());
    host.daemon
        .handlers()
        .attach_group_session_start(Arc::clone(&starts) as Arc<dyn GroupSessionStarts>);
    host.daemon
        .handlers()
        .attach_worktree_free_space(Arc::new(FixedFreeSpace { free_bytes }));
    let owner = a_workspace_in(&host.daemon, THIS_PROJECT).await;
    let queues = SessionWorkQueues::new(host.sessions.path().join("sessions"));
    queues
        .create_for_session(&owner, THIS_PROJECT, 0)
        .expect("the orchestrator gets its queue");
    let repo = host.project_repo();
    World {
        host,
        owner,
        group_id: "g1".to_string(),
        repo,
        starts,
    }
}

async fn a_world() -> World {
    a_world_with_free_space(ROOMY_DISK_FREE).await
}

/// A group item over its members: `stacks` of member ids bottom first, then the `free` ones.
fn a_group(id: &str, stacks: Vec<Vec<&str>>, free: &[&str]) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("Group {id}"),
        group: Some(WorkItemGroup {
            stacks: stacks
                .into_iter()
                .map(|members| GroupStack {
                    number: None,
                    members: members.into_iter().map(str::to_string).collect(),
                })
                .collect(),
            free: free.iter().map(|member| member.to_string()).collect(),
        }),
        ..WorkItem::default()
    }
}

/// A member of `group` on `branch`, stacked on `parents`.
fn a_member(id: &str, group: &str, branch: &str, parents: &[&str]) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("Member {id}"),
        member_of: Some(group.to_string()),
        branch: Some(branch.to_string()),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        ..WorkItem::default()
    }
}

/// A member whose PR has merged: nothing is left to work on for it.
fn a_merged_member(id: &str, group: &str, branch: &str) -> WorkItem {
    WorkItem {
        pr_status: Some(tddy_core::changeset::GithubPrStatus {
            phase: "merged".to_string(),
            url: Some(format!("https://github.com/acme/alpha/pull/{id}")),
            error: None,
        }),
        ..a_member(id, group, branch, &[])
    }
}

/// An item of the queue that belongs to no group.
fn an_item_outside(id: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("Item {id}"),
        ..WorkItem::default()
    }
}

impl World {
    /// The queue holds `items`, replacing what it held.
    fn the_queue_holds(&self, items: Vec<WorkItem>) {
        SessionWorkQueues::new(self.host.sessions.path().join("sessions"))
            .update(&self.owner, |queue| {
                *queue = WorkQueue {
                    version: 1,
                    nodes: items,
                    ..Default::default()
                }
            })
            .expect("the queue is filled");
    }

    fn stacks(&self) -> WorkQueueStore {
        WorkQueueStore::new(self.host.sessions.path())
    }

    /// The queue's node `node_id`.
    fn node_of(&self, node_id: &str) -> WorkItem {
        self.stacks()
            .read(THIS_PROJECT, &self.owner)
            .expect("the queue is stored")
            .stack
            .nodes
            .into_iter()
            .find(|node| node.node_id == node_id)
            .expect("the node is planned")
    }

    /// The queue's group records `session_id` as its own.
    fn the_group_records(&self, session_id: &str) {
        self.stacks()
            .update(THIS_PROJECT, &self.owner, |stack| {
                stack
                    .nodes
                    .iter_mut()
                    .find(|node| node.node_id == self.group_id)
                    .expect("the group is planned")
                    .session_id = Some(session_id.to_string());
            })
            .expect("the queue is stored");
    }

    /// The branches exist in the project's repository, cut from `main`, so a worktree can be
    /// checked out on each.
    fn the_repo_has_branches(&self, branches: &[&str]) {
        for branch in branches {
            git(&self.repo, &["branch", branch, "main"]);
        }
    }

    /// A worktree of the project's repository on `branch`, at the path the tool names them.
    fn a_worktree_on(&self, name: &str, branch: &str) -> PathBuf {
        let path = self.repo.join(".worktrees").join(name);
        git(
            &self.repo,
            &["worktree", "add", path.to_str().unwrap(), branch],
        );
        path
    }

    /// A session record on this host: `.session.yaml` naming `repo_path`, as a session the queue
    /// addresses has.
    fn a_session_record(&self, session_id: &str, repo_path: Option<&Path>) {
        let dir = tddy_core::session_lifecycle::unified_session_dir_path(
            self.host.sessions.path(),
            session_id,
        );
        let mut metadata: tddy_core::SessionMetadata = serde_json::from_value(json!({
            "session_id": session_id,
            "project_id": THIS_PROJECT,
            "created_at": "2026-12-03T10:00:00Z",
            "updated_at": "2026-12-03T10:00:00Z",
            "status": "active",
            "session_type": "workspace",
        }))
        .expect("session metadata");
        metadata.repo_path = repo_path.map(|path| path.display().to_string());
        tddy_core::session_metadata::write_session_metadata(&dir, &metadata)
            .expect("the record is written");
    }

    /// A live member session whose worktree is `worktree`: its record names it and the daemon
    /// holds its main agent, so the record reads as active.
    async fn a_live_session_holding(&self, session_id: &str, worktree: &Path) {
        self.a_session_record(session_id, Some(worktree));
        let _agent = self.host.daemon.holds_a_main_agent(session_id).await;
    }

    /// `caller` calls `tool` with `args` on this host.
    async fn call(&self, caller: &str, tool: &str, args: Value) -> Answer {
        let result = self
            .host
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: caller.to_string(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await;
        match result {
            Ok(response) => {
                let response = response.into_inner();
                Answer {
                    refused: response.is_error,
                    text: if response.is_error {
                        response.error_message
                    } else {
                        response.result_json
                    },
                }
            }
            Err(status) => Answer {
                refused: true,
                text: format!("{:?}: {}", status.code(), status.message()),
            },
        }
    }
}

impl Host {
    /// The project's main repository: the checkout the member worktrees hang off.
    fn project_repo(&self) -> PathBuf {
        read_projects(&self.sessions.path().join("projects"))
            .unwrap()
            .into_iter()
            .find(|row| row.project_id == THIS_PROJECT)
            .map(|row| PathBuf::from(row.main_repo_path))
            .expect("the project is registered")
    }
}

/// A group over the two stack members n1, n2 and the free member n3, whose branches exist.
fn the_group_and_its_members() -> Vec<WorkItem> {
    vec![
        a_group("g1", vec![vec!["n1", "n2"]], &["n3"]),
        a_member("n1", "g1", "feat/alpha/n1", &[]),
        a_member("n2", "g1", "feat/alpha/n2", &["n1"]),
        a_member("n3", "g1", "feat/alpha/n3", &[]),
    ]
}

// ── what a tool call answered ────────────────────────────────────────────────────────────────

/// What came back from a tool call as the agent sees it: an answer, or why there is none. A call
/// the daemon refuses outright is a refusal here too, so a missing tool reads as one.
struct Answer {
    refused: bool,
    text: String,
}

impl Answer {
    fn assert_answered(&self) -> Value {
        assert!(
            !self.refused,
            "expected an answer, was refused: {}",
            self.text
        );
        serde_json::from_str(&self.text).expect("the answer is JSON")
    }

    fn assert_refused_saying(&self, reason: &str) -> &Self {
        assert!(self.refused, "expected a refusal, got {}", self.text);
        assert!(
            self.text.contains(reason),
            "refused, but not naming {reason:?}: {}",
            self.text
        );
        self
    }
}

// ── the tests ────────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn spawning_a_group_session_starts_on_the_first_unmerged_members_branch_and_records_it_on_the_group(
) {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a group whose members n1, n2, n3 all have branches and none has merged
    let world = a_world().await;
    world.the_queue_holds(the_group_and_its_members());
    world.the_repo_has_branches(&["feat/alpha/n1", "feat/alpha/n2", "feat/alpha/n3"]);

    // When the owner spawns the group's session
    let answer = world
        .call(
            &world.owner,
            "work_group_spawn_session",
            json!({
                "group_id": "g1",
                "queue_id": world.owner,
                "session_type": "workspace",
                "prompt": "sweep the stack",
            }),
        )
        .await
        .assert_answered();

    // Then it names the started session and the group ...
    assert_eq!(
        answer,
        json!({ "session_id": THE_GROUP_SESSION, "group_id": "g1" })
    );
    // ... the start ran on the first unmerged member's branch, as the group's session, parented by
    // the owner, with the group as its work item and the brief as its first turn ...
    let started = &world.starts.recorded()[0];
    assert_eq!(started.selected_branch_to_work_on, "feat/alpha/n1");
    assert_eq!(started.branch_worktree_intent, "work_on_selected_branch");
    assert_eq!(started.work_item_id, "g1");
    assert_eq!(started.work_queue_parent, world.owner);
    assert_eq!(started.session_type, "workspace");
    assert!(
        started.initial_prompt.contains("sweep the stack"),
        "the operator's prompt is in the brief: {}",
        started.initial_prompt
    );
    // ... and the group records the session as its own
    assert_eq!(
        world.node_of("g1").session_id,
        Some(THE_GROUP_SESSION.to_string())
    );
}

#[tokio::test]
async fn the_group_sessions_brief_lists_every_member_in_group_order() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given the same group, whose members are the stack n1, n2 bottom first and the free n3
    let world = a_world().await;
    world.the_queue_holds(the_group_and_its_members());
    world.the_repo_has_branches(&["feat/alpha/n1", "feat/alpha/n2", "feat/alpha/n3"]);

    // When the owner spawns the group's session
    world
        .call(
            &world.owner,
            "work_group_spawn_session",
            json!({ "group_id": "g1", "queue_id": world.owner, "session_type": "workspace" }),
        )
        .await
        .assert_answered();

    // Then the brief lists every member in group order, each with its branch, its base — the
    // nearest unmerged parent's branch for n2, the trunk for the rest — and its phase
    let brief = &world.starts.recorded()[0].initial_prompt;
    let n1_line = "  n1  -  branch feat/alpha/n1  base main  phase planned\n";
    let n2_line = "  n2  -  branch feat/alpha/n2  base feat/alpha/n1  phase planned\n";
    let n3_line = "  n3  -  branch feat/alpha/n3  base main  phase planned\n";
    let (n1_at, n2_at, n3_at) = (
        brief
            .find(n1_line)
            .unwrap_or_else(|| panic!("the brief names n1: {brief}")),
        brief
            .find(n2_line)
            .unwrap_or_else(|| panic!("the brief names n2: {brief}")),
        brief
            .find(n3_line)
            .unwrap_or_else(|| panic!("the brief names n3: {brief}")),
    );
    assert!(n1_at < n2_at && n2_at < n3_at, "the member order: {brief}");
    assert!(
        brief.contains("work_group_member_worktree") && brief.contains("work_group_status"),
        "the brief names the two tools: {brief}"
    );
}

#[tokio::test]
async fn spawning_is_refused_for_a_group_with_a_live_session_or_no_unmerged_member() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a group whose session is the live session `THE_GROUP_SESSION`
    let world = a_world().await;
    world.the_queue_holds(the_group_and_its_members());
    world.the_repo_has_branches(&["feat/alpha/n1", "feat/alpha/n2", "feat/alpha/n3"]);
    world.the_group_records(THE_GROUP_SESSION);
    world
        .a_live_session_holding(THE_GROUP_SESSION, &world.repo)
        .await;

    // When the owner spawns the group's session
    let refused = world
        .call(
            &world.owner,
            "work_group_spawn_session",
            json!({ "group_id": "g1", "queue_id": world.owner, "session_type": "workspace" }),
        )
        .await;

    // Then it is refused naming the live session, and no start was asked
    refused.assert_refused_saying(THE_GROUP_SESSION);

    // Given the same group with no session and every member merged
    world.the_queue_holds(vec![
        a_group("g1", vec![vec!["n1", "n2"]], &["n3"]),
        a_merged_member("n1", "g1", "feat/alpha/n1"),
        a_merged_member("n2", "g1", "feat/alpha/n2"),
        a_merged_member("n3", "g1", "feat/alpha/n3"),
    ]);

    // When the owner spawns the group's session
    let refused = world
        .call(
            &world.owner,
            "work_group_spawn_session",
            json!({ "group_id": "g1", "queue_id": world.owner, "session_type": "workspace" }),
        )
        .await;

    // Then it is refused naming that no member is left to start on, and no start was asked
    refused.assert_refused_saying("no member to start");
    assert!(
        world.starts.recorded().is_empty(),
        "no start was asked for a refused spawn"
    );
}

#[tokio::test]
async fn the_group_session_gets_a_new_worktree_for_another_member_and_the_same_path_again() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given the group's session, recorded on the group, and member n2 whose branch has no worktree
    let world = a_world().await;
    world.the_queue_holds(the_group_and_its_members());
    world.the_repo_has_branches(&["feat/alpha/n1", "feat/alpha/n2", "feat/alpha/n3"]);
    world.the_group_records(THE_GROUP_SESSION);
    world.a_session_record(THE_GROUP_SESSION, Some(&world.repo));

    // When the group's session asks for n2's worktree, twice
    let args = || {
        json!({
            "group_id": "g1",
            "item_id": "n2",
            "queue_id": world.owner,
        })
    };
    let first = world
        .call(THE_GROUP_SESSION, "work_group_member_worktree", args())
        .await
        .assert_answered();
    let second = world
        .call(THE_GROUP_SESSION, "work_group_member_worktree", args())
        .await
        .assert_answered();

    // Then the first answer names a new worktree on n2's branch, which exists in the
    // repository's `.worktrees` ...
    let expected = world.repo.join(".worktrees").join("feat-alpha-n2");
    assert_eq!(
        Path::new(first["worktree"].as_str().expect("a worktree path"))
            .file_name()
            .and_then(|name| name.to_str()),
        Some("feat-alpha-n2"),
        "{first}"
    );
    assert!(expected.is_dir(), "the worktree was created");
    assert_eq!(
        git_stdout(&expected, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "feat/alpha/n2"
    );
    // ... and the second answers the same path, nothing new created
    assert_eq!(
        Path::new(second["worktree"].as_str().expect("a worktree path")),
        Path::new(first["worktree"].as_str().expect("a worktree path")),
        "{second}"
    );
    assert_eq!(
        git_stdout(&world.repo, &["worktree", "list", "--porcelain"])
            .lines()
            .filter(|line| line.starts_with("worktree ") && line.contains("feat-alpha"))
            .count(),
        1,
        "the one member worktree"
    );
}

#[tokio::test]
async fn an_existing_worktree_for_the_members_branch_is_reused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given the group's session, and member n2 whose branch already has a worktree no live session
    // holds
    let world = a_world().await;
    world.the_queue_holds(the_group_and_its_members());
    world.the_repo_has_branches(&["feat/alpha/n2"]);
    world.the_group_records(THE_GROUP_SESSION);
    world.a_session_record(THE_GROUP_SESSION, Some(&world.repo));
    let existing = world.a_worktree_on("made-earlier", "feat/alpha/n2");

    // When the group's session asks for n2's worktree
    let answer = world
        .call(
            THE_GROUP_SESSION,
            "work_group_member_worktree",
            json!({ "group_id": "g1", "item_id": "n2", "queue_id": world.owner }),
        )
        .await
        .assert_answered();

    // Then the existing worktree is answered, and no second worktree was made
    assert_eq!(
        Path::new(answer["worktree"].as_str().expect("a worktree path"))
            .file_name()
            .and_then(|name| name.to_str()),
        Some("made-earlier"),
        "{answer}"
    );
    assert!(
        !world.repo.join(".worktrees").join("feat-alpha-n2").exists(),
        "no worktree was created at the derived name"
    );
    assert!(
        git_stdout(&world.repo, &["worktree", "list", "--porcelain"]).contains("made-earlier"),
        "the reused worktree is the one the repository keeps"
    );
    assert_eq!(
        git_stdout(&existing, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "feat/alpha/n2"
    );
}

#[tokio::test]
async fn a_member_worktree_is_refused_for_a_non_member_a_merged_member_a_held_worktree_and_low_disk(
) {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given the group's session, member n2 whose worktree a live member session holds, member n3
    // merged, member n4 with a branch and no worktree, and n9 outside the group — on a disk just
    // under the low-space floor
    let world = a_world_with_free_space(LOW_DISK_FREE).await;
    world.the_queue_holds(vec![
        a_group("g1", vec![vec!["n1", "n2", "n3", "n4"]], &[]),
        a_member("n1", "g1", "feat/alpha/n1", &[]),
        a_member("n2", "g1", "feat/alpha/n2", &["n1"]),
        a_merged_member("n3", "g1", "feat/alpha/n3"),
        a_member("n4", "g1", "feat/alpha/n4", &[]),
        an_item_outside("n9"),
    ]);
    world.the_repo_has_branches(&["feat/alpha/n1", "feat/alpha/n2", "feat/alpha/n4"]);
    world.the_group_records(THE_GROUP_SESSION);
    world.a_session_record(THE_GROUP_SESSION, Some(&world.repo));
    let held = world.a_worktree_on("feat-alpha-n2", "feat/alpha/n2");
    world.a_live_session_holding("member-session", &held).await;
    let asks =
        |item_id: &str| json!({ "group_id": "g1", "item_id": item_id, "queue_id": world.owner });

    // When the group's session asks for each member's worktree in turn
    let not_a_member = world
        .call(THE_GROUP_SESSION, "work_group_member_worktree", asks("n9"))
        .await;
    let merged = world
        .call(THE_GROUP_SESSION, "work_group_member_worktree", asks("n3"))
        .await;
    let held_by_a_live_session = world
        .call(THE_GROUP_SESSION, "work_group_member_worktree", asks("n2"))
        .await;
    let low_disk = world
        .call(THE_GROUP_SESSION, "work_group_member_worktree", asks("n4"))
        .await;

    // Then each is refused naming why: the item outside the group, the merged member, the live
    // session holding n2's worktree, and the free space and the floor ...
    not_a_member.assert_refused_saying("is not a member of group 'g1'");
    merged.assert_refused_saying("merged");
    held_by_a_live_session.assert_refused_saying("member-session");
    low_disk
        .assert_refused_saying("24 GiB")
        .assert_refused_saying("25 GiB");
    // ... and no worktree was created for any of them
    assert!(
        !world.repo.join(".worktrees").join("feat-alpha-n4").exists(),
        "no worktree was created behind a refusal"
    );
}

#[tokio::test]
async fn the_queue_owner_is_not_served_work_group_member_worktree() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a group whose session is the group's own, not the owner's
    let world = a_world().await;
    world.the_queue_holds(the_group_and_its_members());
    world.the_repo_has_branches(&["feat/alpha/n2"]);
    world.the_group_records(THE_GROUP_SESSION);
    world.a_session_record(THE_GROUP_SESSION, Some(&world.repo));

    // When the queue's owner asks for a member's worktree
    let refused = world
        .call(
            &world.owner,
            "work_group_member_worktree",
            json!({ "group_id": "g1", "item_id": "n2", "queue_id": world.owner }),
        )
        .await;

    // Then it is refused: the tool is the session the group records alone
    refused.assert_refused_saying("is not the session of group 'g1'");
}
