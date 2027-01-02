//! Acceptance: the PR-stack git tools are daemon exec tools that run git **on the daemon, in each
//! node's own worktree** (`#orchestrators` 10/11). Main — a read-only session with no checkout of
//! the nodes' branches — merges, closes and repoints a node's PR; `work_item_set_parents` rebases a node in
//! its own worktree and pushes it to the project's remote; a node whose worktree is dirty or whose
//! session is running is refused untouched; `work_item_resolve_conflicts { delegate }` asks the node's
//! session to resolve the paths — a running one by a new turn, a stopped one resumed with it;
//! `work_item_spawn_session` starts the node's session linked to main; and all six act on a stack another
//! host holds through forwarding.
//!
//! Each host's project points at a real repository whose only remote is a bare repository named
//! `upstream` (no `origin`), so a push that lands proves it went to the project's remote. A node's
//! worktree is a real session's worktree. Stacks are the project's records (`WorkQueueStore`),
//! read back through the real store. GitHub is a recording stand-in attached to the daemon
//! (`RpcHandlers::attach_stack_github`); the project is a Local gh one, so its account's token is
//! what the host's `gh` stub answers. A running session's agent is a recording stand-in on its main
//! terminal and a stopped one's is a stub `claude` the host really resumes, as the
//! `SendSessionMessage` / `ResumeSession` suite has them (`#orchestrators` 4/11). Cross-host calls go
//! through `support`'s in-memory peer forwarder, never LiveKit.
//!
//! Sequencing: every test here is served through `#orchestrators` 7/11's caller classification
//! (`work_queue_caller_of`) and `queue_id` addressing (`addressed_stack_id`), and the cross-host test
//! through its forwarding — they pass only once that node is green as well as this one.
//!
//! PRD: docs/ft/coder/1-WIP/PRD-2026-11-10-stack-git-tools.md
//! Changeset: docs/dev/1-WIP/2026-11-10-stack-git-tools.md

#[path = "../../../tests/support/mod.rs"]
mod support;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_as_current_user_with_gh_at, a_host_running_claude_as_with_gh_at, a_workspace_in, git,
    git_stdout, session_started_by, Host, InProcessPeers, HOST_A, HOST_B, THIS_PROJECT,
};
use tddy_core::changeset::{
    read_changeset_on, write_changeset_on, GithubPrStatus, WorkItem, WorkQueue,
};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::session_work_queue::SessionWorkQueues;
use tddy_core::work_queue_store::WorkQueueStore;
use tddy_core::WorkflowError;
use tddy_daemon_rpc::exec_tool::work_queue_tools::{WorkQueueGithub, WorkQueueGithubClients};
use tddy_github_api::api::pr_api::{
    CheckRun, GithubPrApi, GithubPrInsightApi, PrDetail, PrFile, PrIssueComment, PrLookupOutcome,
    PrRef, PrReview, PrReviewComment, PrSearchHit, PrSearchQuery,
};
use tddy_projects::project_storage::{read_projects_on, write_projects_on};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_testing_commons::gh_cli::a_gh_cli;
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};
use tddy_tool_engine::EXEC_TOOL_SERVICE;
use tddy_work_queue::port::LocalWorkQueueEngine;

/// The token the project's account resolves to: what the host's `gh` stub answers.
const PROJECTS_ACCOUNT_TOKEN: &str = "gho_the_projects_account";
const REPO: &str = "acme/alpha";
/// The project's only remote. There is no `origin`.
const PROJECT_REMOTE: &str = "upstream";
const DEFAULT_BRANCH: &str = "main";
/// The file a node's branch and its base both change, differently.
const CONFLICTING_FILE: &str = "shared.txt";
const TEST_MODEL: &str = "claude-opus-4-8";
/// How long a stand-in agent is given to start, and a typed byte or a started session to arrive.
const WAIT_TIMEOUT: Duration = Duration::from_secs(30);
/// What a stand-in agent prints once its terminal is raw and it is recording.
const READY_MARKER: &str = "READY";

// ── GitHub ───────────────────────────────────────────────────────────────────────────────────

/// What the stand-in GitHub was asked: every client built as `(repo, token)`, every merge, close
/// and base change.
#[derive(Default)]
struct GithubRecord {
    clients: Vec<(String, String)>,
    merged: Vec<u64>,
    /// The `merge_method` each merge named, in order (`#queue-truth` 2/12).
    merge_methods: Vec<(u64, String)>,
    closed: Vec<u64>,
    rebased: Vec<(u64, String)>,
    /// The open pull request of each head branch.
    open_prs: HashMap<String, u64>,
}

/// GitHub as the stack tools reach it: a branch's open pull request is the one a test opened on it,
/// and a merge, a close and a base change are recorded and accepted.
#[derive(Clone, Default)]
struct RecordingGithub(Arc<Mutex<GithubRecord>>);

impl RecordingGithub {
    fn has_an_open_pr(&self, branch: &str, number: u64) {
        self.0
            .lock()
            .unwrap()
            .open_prs
            .insert(branch.to_string(), number);
    }
    fn clients_built(&self) -> Vec<(String, String)> {
        self.0.lock().unwrap().clients.clone()
    }
    fn merged(&self) -> Vec<u64> {
        self.0.lock().unwrap().merged.clone()
    }
    fn merge_methods(&self) -> Vec<(u64, String)> {
        self.0.lock().unwrap().merge_methods.clone()
    }
    fn closed(&self) -> Vec<u64> {
        self.0.lock().unwrap().closed.clone()
    }
    fn base_changes(&self) -> Vec<(u64, String)> {
        self.0.lock().unwrap().rebased.clone()
    }
}

#[async_trait::async_trait]
impl WorkQueueGithubClients for RecordingGithub {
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

    fn client_for(&self, repo: &str, token: &str) -> Box<dyn WorkQueueGithub> {
        self.0
            .lock()
            .unwrap()
            .clients
            .push((repo.to_string(), token.to_string()));
        Box::new(self.clone())
    }
}

fn not_served(what: &str) -> WorkflowError {
    WorkflowError::WriteFailed(format!("the stand-in GitHub serves no {what}"))
}

impl GithubPrApi for RecordingGithub {
    fn get_open_pr(&self, head_branch: &str) -> Result<Option<PrRef>, WorkflowError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .open_prs
            .get(head_branch)
            .map(|number| PrRef {
                number: *number,
                head_sha: String::new(),
                base_branch: String::new(),
                url: format!("https://github.com/{REPO}/pull/{number}"),
            }))
    }
    fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
        PrLookupOutcome::NotFound
    }
    fn merge_pr(&self, number: u64) -> Result<String, WorkflowError> {
        self.merge_pr_with(number, "merge")
    }
    fn merge_pr_with(&self, number: u64, merge_method: &str) -> Result<String, WorkflowError> {
        let mut record = self.0.lock().unwrap();
        record.merged.push(number);
        record
            .merge_methods
            .push((number, merge_method.to_string()));
        Ok(format!("merge-sha-{number}"))
    }
    fn patch_pr_base(&self, number: u64, new_base: &str) -> Result<(), WorkflowError> {
        self.0
            .lock()
            .unwrap()
            .rebased
            .push((number, new_base.to_string()));
        Ok(())
    }
    fn create_pr(
        &self,
        _head: &str,
        _base: &str,
        _title: &str,
        _body: &str,
    ) -> Result<u64, WorkflowError> {
        Err(not_served("PR creation"))
    }
    fn disable_auto_merge(&self, _number: u64) -> Result<(), WorkflowError> {
        Ok(())
    }
    fn close_pr(&self, number: u64) -> Result<(), WorkflowError> {
        self.0.lock().unwrap().closed.push(number);
        Ok(())
    }
}

impl GithubPrInsightApi for RecordingGithub {
    fn get_pr(&self, _number: u64) -> Result<PrDetail, WorkflowError> {
        Err(not_served("PR read"))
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
        Err(not_served("title/body edit"))
    }
}

// ── the world ────────────────────────────────────────────────────────────────────────────────

/// Two hosts of one project, each reaching the stand-in GitHub, each project repository pushing to
/// its own bare `upstream`, with main on host-a.
struct World {
    a: Host,
    b: Host,
    peers: Arc<InProcessPeers>,
    github: RecordingGithub,
    main: String,
    /// The bare `upstream` of host-a's and host-b's project repository.
    remotes: (tempfile::TempDir, tempfile::TempDir),
    _gh: tempfile::TempDir,
    _claude: Option<AClaudeStub>,
}

fn a_gh_answering_the_projects_account() -> (tempfile::TempDir, PathBuf) {
    let gh_dir = tempfile::tempdir().unwrap();
    let gh = a_gh_cli(gh_dir.path())
        .logged_in_as("acme-bot", 7)
        .with_token(PROJECTS_ACCOUNT_TOKEN)
        .build();
    (gh_dir, gh)
}

async fn a_world() -> World {
    let (gh_dir, gh) = a_gh_answering_the_projects_account();
    let peers = Arc::new(InProcessPeers::default());
    let a = a_host_as_current_user_with_gh_at(HOST_A, &peers, &gh);
    let b = a_host_as_current_user_with_gh_at(HOST_B, &peers, &gh);
    a_world_of(a, b, peers, gh_dir, None).await
}

/// [`a_world`] whose host-a settles its git's SSH key through `gate` (`#key-unlock` 5/7).
async fn a_world_with_a_key_gate(
    gate: Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>,
) -> World {
    let (gh_dir, gh) = a_gh_answering_the_projects_account();
    let peers = Arc::new(InProcessPeers::default());
    let a = support::a_host_as_current_user_with_gh_and_key_gate_at(HOST_A, &peers, &gh, gate);
    let b = a_host_as_current_user_with_gh_at(HOST_B, &peers, &gh);
    a_world_of(a, b, peers, gh_dir, None).await
}

/// [`a_world`] whose host-a resumes `claude-cli` sessions with a stub `claude` it really spawns.
async fn a_world_resuming_claude() -> World {
    let (gh_dir, gh) = a_gh_answering_the_projects_account();
    let claude = AClaudeStub::new();
    let peers = Arc::new(InProcessPeers::default());
    let a = a_host_running_claude_as_with_gh_at(HOST_A, &peers, &claude.binary(), &gh);
    let b = a_host_as_current_user_with_gh_at(HOST_B, &peers, &gh);
    a_world_of(a, b, peers, gh_dir, Some(claude)).await
}

async fn a_world_of(
    a: Host,
    b: Host,
    peers: Arc<InProcessPeers>,
    gh: tempfile::TempDir,
    claude: Option<AClaudeStub>,
) -> World {
    let github = RecordingGithub::default();
    let remote_a = a.pushes_only_to_a_bare_upstream();
    let remote_b = b.pushes_only_to_a_bare_upstream();
    for host in [&a, &b] {
        host.project_is_on_github_acting_as_the_hosts_gh();
        host.daemon
            .handlers()
            .attach_stack_github(Arc::new(github.clone()));
        host.daemon
            .handlers()
            .attach_work_queue_engine(Arc::new(LocalWorkQueueEngine));
    }
    let main = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&main);
    World {
        a,
        b,
        peers,
        github,
        main,
        remotes: (remote_a, remote_b),
        _gh: gh,
        _claude: claude,
    }
}

impl World {
    fn remote_of(&self, host: &Host) -> &Path {
        if std::ptr::eq(host, &self.a) {
            self.remotes.0.path()
        } else {
            self.remotes.1.path()
        }
    }

    /// The tip of `branch` on `host`'s project remote, if it has one.
    fn remote_tip(&self, host: &Host, branch: &str) -> String {
        git_stdout(
            self.remote_of(host),
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch}"),
            ],
        )
    }

    /// The project's default branch moves on by one commit on `host`'s remote — one changing
    /// `file` to `contents` — so a node forked before it is behind its base.
    fn the_default_branch_moves_on(&self, host: &Host, file: &str, contents: &str) {
        let repo = host.project_repo();
        git(&repo, &["checkout", "-q", DEFAULT_BRANCH]);
        std::fs::write(repo.join(file), contents).unwrap();
        git(&repo, &["add", file]);
        git(&repo, &["commit", "-q", "-m", &format!("base: {file}")]);
        git(&repo, &["push", "-q", PROJECT_REMOTE, DEFAULT_BRANCH]);
        git(&repo, &["fetch", "-q", PROJECT_REMOTE]);
    }

    /// Call `tool` as main on host-a.
    async fn main_calls(&self, tool: &str, args: Value) -> Answer {
        call(&self.a, &self.main, tool, args).await
    }
}

impl Host {
    fn session_dir(&self, session_id: &str) -> PathBuf {
        unified_session_dir_path(self.sessions.path(), session_id)
    }

    fn stacks(&self) -> WorkQueueStore {
        WorkQueueStore::with_fs(
            self.sessions.path(),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )
    }

    /// The project's main repository on this host: the checkout its session worktrees hang off.
    fn project_repo(&self) -> PathBuf {
        read_projects_on(
            &tddy_fs_testing::DiskFs,
            &self.sessions.path().join("projects"),
        )
        .unwrap()
        .into_iter()
        .find(|row| row.project_id == THIS_PROJECT)
        .map(|row| PathBuf::from(row.main_repo_path))
        .expect("the project is registered")
    }

    /// The project's repository loses `origin` and gains a bare `upstream`, which the project's row
    /// names as its remote. Answers the bare repository.
    fn pushes_only_to_a_bare_upstream(&self) -> tempfile::TempDir {
        let bare = tempfile::tempdir().unwrap();
        git(bare.path(), &["init", "-q", "--bare", "-b", DEFAULT_BRANCH]);
        let repo = self.project_repo();
        git(&repo, &["remote", "remove", "origin"]);
        git(
            &repo,
            &[
                "remote",
                "add",
                PROJECT_REMOTE,
                bare.path().to_str().unwrap(),
            ],
        );
        git(&repo, &["push", "-q", "-u", PROJECT_REMOTE, DEFAULT_BRANCH]);
        git(&repo, &["fetch", "-q", PROJECT_REMOTE]);
        self.edit_project_row(|row| {
            row.remote_name = Some(PROJECT_REMOTE.to_string());
            row.main_branch_ref = Some(format!("{PROJECT_REMOTE}/{DEFAULT_BRANCH}"));
        });
        bare
    }

    /// The project's row names the GitHub repository and acts as the host's `gh` login.
    fn project_is_on_github_acting_as_the_hosts_gh(&self) {
        self.edit_project_row(|row| {
            row.git_url = format!("https://github.com/{REPO}.git");
            row.local_gh = true;
        });
    }

    fn edit_project_row(&self, edit: impl Fn(&mut tddy_projects::project_storage::ProjectData)) {
        let projects_dir = self.sessions.path().join("projects");
        let rows = read_projects_on(&tddy_fs_testing::DiskFs, &projects_dir)
            .unwrap()
            .into_iter()
            .map(|mut row| {
                if row.project_id == THIS_PROJECT {
                    edit(&mut row);
                }
                row
            })
            .collect::<Vec<_>>();
        write_projects_on(&tddy_fs_testing::DiskFs, &projects_dir, &rows).unwrap();
    }

    /// A work queue of the project held by this host, owned by the session `owner`, its items
    /// `planned`. A queue's id is its owner's; answers it. A second call for the same owner
    /// replaces that queue's items.
    fn holds_a_stack(&self, owner: &str, planned: Vec<WorkItem>) -> String {
        let queues = SessionWorkQueues::with_fs(
            self.sessions.path().join("sessions"),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        );
        if queues.read(owner).unwrap().is_none() {
            queues.create_for_session(owner, THIS_PROJECT, 0).unwrap();
        }
        queues
            .update(owner, |queue| {
                *queue = WorkQueue {
                    version: 1,
                    nodes: planned,
                    ..Default::default()
                }
            })
            .unwrap();
        owner.to_string()
    }

    fn node_of(&self, queue_id: &str, node_id: &str) -> WorkItem {
        self.stacks()
            .read(THIS_PROJECT, queue_id)
            .unwrap()
            .stack
            .nodes
            .into_iter()
            .find(|n| n.node_id == node_id)
            .expect("the node is planned")
    }

    fn update_node(&self, queue_id: &str, node_id: &str, edit: impl Fn(&mut WorkItem)) {
        self.stacks()
            .update(THIS_PROJECT, queue_id, |stack| {
                let node = stack
                    .nodes
                    .iter_mut()
                    .find(|n| n.node_id == node_id)
                    .expect("the node is planned");
                edit(node);
            })
            .unwrap();
    }

    /// Bind `node_id` of `queue_id` to `session_id`, started by `orchestrator`: the node records the
    /// session and the branch its worktree holds, which gets one commit adding `<node_id>.txt` on
    /// top of `fork_from` (the default branch when `None`) and is pushed to the project's remote.
    /// Answers the node's worktree.
    fn binds_a_node_to(
        &self,
        orchestrator: &str,
        queue_id: &str,
        node_id: &str,
        session_id: &str,
        fork_from: Option<&str>,
    ) -> NodeWorktree {
        let dir = self.session_dir(session_id);
        let mut changeset = read_changeset_on(&tddy_fs_testing::DiskFs, &dir).unwrap_or_default();
        changeset.orchestrator_session_id = Some(orchestrator.to_string());
        write_changeset_on(&tddy_fs_testing::DiskFs, &dir, &changeset).unwrap();
        let worktree = self.worktree_of(session_id);
        let branch = git_stdout(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]);
        let base = fork_from
            .map(str::to_string)
            .unwrap_or_else(|| format!("{PROJECT_REMOTE}/{DEFAULT_BRANCH}"));
        git(&worktree, &["reset", "-q", "--hard", &base]);
        let node = NodeWorktree {
            session_id: session_id.to_string(),
            branch: branch.clone(),
            path: worktree,
        };
        node.commits(&format!("{node_id}.txt"), node_id);
        git(&node.path, &["push", "-q", "-f", PROJECT_REMOTE, &branch]);
        self.update_node(queue_id, node_id, |n| {
            n.session_id = Some(session_id.to_string());
            n.branch = Some(branch.clone());
        });
        node
    }

    /// [`Self::binds_a_node_to`] a new workspace session of the project on this host.
    async fn a_node_session(
        &self,
        orchestrator: &str,
        queue_id: &str,
        node_id: &str,
        fork_from: Option<&str>,
    ) -> NodeWorktree {
        let session_id = a_workspace_in(&self.daemon, THIS_PROJECT).await;
        self.binds_a_node_to(orchestrator, queue_id, node_id, &session_id, fork_from)
    }

    /// `node_id` of `queue_id` records its open pull request, number `number`, which GitHub reports
    /// as the open pull request of the node's branch.
    fn node_has_an_open_pr(
        &self,
        github: &RecordingGithub,
        queue_id: &str,
        node_id: &str,
        number: u64,
    ) {
        self.update_node(queue_id, node_id, |n| {
            n.pr_status = Some(GithubPrStatus {
                phase: "open".to_string(),
                url: Some(format!("https://github.com/{REPO}/pull/{number}")),
                error: None,
            });
        });
        let branch = self
            .node_of(queue_id, node_id)
            .branch
            .expect("a node with a PR owns a branch");
        github.has_an_open_pr(&branch, number);
    }

    /// Record `session_id` as running: the daemon holds a live main agent for it.
    async fn session_is_running(&self, session_id: &str, session_type: &str) {
        let _main = self.daemon.holds_a_main_agent(session_id).await;
        let dir = self.session_dir(session_id);
        let mut meta = tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &dir).unwrap();
        meta.session_type = Some(session_type.to_string());
        meta.status = "active".to_string();
        meta.activity_status = Some("Running".to_string());
        tddy_core::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &meta,
        )
        .unwrap();
    }

    /// Whether the session's changeset names `orchestrator` as its orchestrator.
    fn orchestrator_of(&self, session_id: &str) -> Option<String> {
        read_changeset_on(&tddy_fs_testing::DiskFs, &self.session_dir(session_id))
            .ok()
            .and_then(|c| c.orchestrator_session_id)
    }
}

/// A node's worktree: a real session's, on the branch the node owns.
struct NodeWorktree {
    session_id: String,
    branch: String,
    path: PathBuf,
}

impl NodeWorktree {
    /// Commit `file` with `contents` on the node's branch.
    fn commits(&self, file: &str, contents: &str) {
        std::fs::write(self.path.join(file), contents).unwrap();
        git(&self.path, &["add", file]);
        git(
            &self.path,
            &["commit", "-q", "-m", &format!("node: {file}")],
        );
    }

    /// Commit a change to [`CONFLICTING_FILE`] the base does not have, and push it.
    fn changes_the_conflicting_file(&self) {
        self.commits(CONFLICTING_FILE, "the node's version\n");
        git(
            &self.path,
            &["push", "-q", "-f", PROJECT_REMOTE, &self.branch],
        );
    }

    fn head(&self) -> String {
        git_stdout(&self.path, &["rev-parse", "HEAD"])
    }

    fn status(&self) -> String {
        git_stdout(&self.path, &["status", "--porcelain"])
    }

    /// Whether `commit` is an ancestor of the node's branch.
    fn contains(&self, commit: &str) -> bool {
        tddy_workspace_bins::git_stub::command()
            .args(["merge-base", "--is-ancestor", commit, "HEAD"])
            .current_dir(&self.path)
            .status()
            .unwrap()
            .success()
    }

    /// Whether a merge is left in progress in the worktree.
    fn has_a_merge_in_progress(&self) -> bool {
        let git_dir = git_stdout(&self.path, &["rev-parse", "--absolute-git-dir"]);
        Path::new(&git_dir).join("MERGE_HEAD").exists()
    }
}

/// A planned node with `parents`, no branch and no session.
fn planned(node_id: &str, parents: &[&str]) -> WorkItem {
    WorkItem {
        node_id: node_id.to_string(),
        title: format!("Node {node_id}"),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        ..WorkItem::default()
    }
}

/// [`planned`], with a branch to be created when its session is started.
fn planned_on(node_id: &str, branch_suggestion: &str) -> WorkItem {
    WorkItem {
        branch_suggestion: Some(branch_suggestion.to_string()),
        ..planned(node_id, &[])
    }
}

fn phase_of(node: &WorkItem) -> Option<String> {
    node.pr_status.as_ref().map(|s| s.phase.clone())
}

fn internal_status_of(node: &WorkItem) -> Option<String> {
    node.internal_status.as_ref().map(|s| s.kind.clone())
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

async fn call(host: &Host, caller: &str, tool: &str, args: Value) -> Answer {
    let result = host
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

/// The conflicting paths a `work_item_resolve_conflicts` answer names.
fn conflicts_in(answer: &Value) -> Vec<String> {
    answer["conflicts"]
        .as_array()
        .expect("a conflicts answer lists conflicts")
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect()
}

// ── agents ───────────────────────────────────────────────────────────────────────────────────

/// The shell that puts a PTY in raw mode, turns bracketed paste on, announces itself and then
/// appends every byte it is typed to `record`.
fn a_recording_agent_script(record: &Path) -> String {
    format!(
        "stty raw echo -echoctl\nprintf '\\033[?2004h{READY_MARKER}\\r\\n'\nexec cat >> '{}'\n",
        record.display()
    )
}

/// A stand-in agent on a running session's main terminal, and the file holding every byte typed
/// into it.
struct RecordingAgent {
    _dir: tempfile::TempDir,
    record: PathBuf,
}

impl RecordingAgent {
    async fn on_the_main_terminal_of(host: &Host, session_id: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let record = dir.path().join("typed.bin");
        let script = dir.path().join("stand_in_agent.sh");
        std::fs::write(
            &script,
            format!("#!/bin/sh\n{}", a_recording_agent_script(&record)),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let handle = host
            .terminals
            .start_with_options(
                session_id,
                host.worktree_of(session_id),
                TEST_MODEL,
                vec![script.to_str().unwrap().to_string()],
                "claude-cli",
                None,
                None,
                Vec::new(),
                Vec::new(),
                None,
            )
            .await
            .expect("the main terminal starts");
        a_capture_showing(&handle.capture, READY_MARKER, PTY_STUB_OUTPUT).await;
        Self { _dir: dir, record }
    }

    async fn a_submitted_turn(&self) -> String {
        a_submitted_turn_in(&self.record).await
    }
}

/// What an agent recording into `record` was typed once a turn was submitted (Enter), as text.
async fn a_submitted_turn_in(record: &Path) -> String {
    let deadline = tokio::time::Instant::now() + WAIT_TIMEOUT;
    loop {
        let typed = std::fs::read(record).unwrap_or_default();
        if typed.ends_with(b"\r") || tokio::time::Instant::now() >= deadline {
            return String::from_utf8_lossy(&typed).into_owned();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A stub `claude` the host really spawns: it appends its argv to `argv.txt` beside itself, then
/// records what it is typed into `typed.bin` beside itself.
struct AClaudeStub {
    dir: tempfile::TempDir,
}

impl AClaudeStub {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("claude");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$@\" >> '{}'\n{}",
                dir.path().join("argv.txt").display(),
                a_recording_agent_script(&dir.path().join("typed.bin"))
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Self { dir }
    }

    fn binary(&self) -> PathBuf {
        self.dir.path().join("claude")
    }

    fn typed(&self) -> PathBuf {
        self.dir.path().join("typed.bin")
    }

    fn launches(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("argv.txt"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl World {
    fn claude(&self) -> &AClaudeStub {
        self._claude.as_ref().expect("this world resumes claude")
    }

    /// A claude-cli session main started on host-a and then terminated: a stopped session with a
    /// worktree and a conversation to resume.
    async fn a_stopped_claude_cli_session(&self) -> String {
        let started = self
            .main_calls(
                "StartSession",
                json!({ "session_type": "claude-cli", "model": TEST_MODEL }),
            )
            .await;
        started.assert_answered();
        let session = session_started_by(&self.a.daemon, &self.main, &started.text).await;
        let handle = self
            .a
            .terminals
            .get(&session)
            .await
            .expect("the session's agent was spawned");
        a_capture_showing(&handle.capture, READY_MARKER, PTY_STUB_OUTPUT).await;
        self.main_calls("TerminateSession", json!({ "session_id": session }))
            .await
            .assert_answered();
        self.until_listed_stopped(&session).await;
        session
    }

    async fn until_listed_stopped(&self, session: &str) {
        let deadline = tokio::time::Instant::now() + WAIT_TIMEOUT;
        loop {
            let listed = self
                .main_calls("ListProjectSessions", json!({}))
                .await
                .assert_answered();
            let active = listed["sessions"]
                .as_array()
                .expect("a sessions array")
                .iter()
                .find(|row| row["session_id"] == session)
                .map(|row| row["is_active"] == true);
            if active == Some(false) {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "session {session} is still listed as {listed}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Wait until `node_id` of `queue_id` on `host` is bound to a session, and answer that node.
    async fn until_the_node_is_bound(
        &self,
        host: &Host,
        queue_id: &str,
        node_id: &str,
    ) -> WorkItem {
        let deadline = tokio::time::Instant::now() + WAIT_TIMEOUT;
        loop {
            let node = host.node_of(queue_id, node_id);
            if node.session_id.is_some() || tokio::time::Instant::now() >= deadline {
                return node;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

// ── the tests ────────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn main_merges_closes_and_repoints_a_nodes_pr_from_a_read_only_session() {
    // Given a stack on host-a: n1 and n2 each with an open PR, and n3 stacked on n1 with an open PR;
    // the default branch has moved on since n3 forked
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(
        &world.main,
        vec![
            planned("n1", &[]),
            planned("n2", &[]),
            planned("n3", &["n1"]),
        ],
    );
    let n1 = a.a_node_session(&world.main, &queue_id, "n1", None).await;
    a.a_node_session(&world.main, &queue_id, "n2", None).await;
    let n3 = a
        .a_node_session(&world.main, &queue_id, "n3", Some(&n1.branch))
        .await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n1", 41);
    a.node_has_an_open_pr(&world.github, &queue_id, "n2", 42);
    a.node_has_an_open_pr(&world.github, &queue_id, "n3", 43);
    world.the_default_branch_moves_on(a, "base.txt", "moved on\n");
    let base_tip = world.remote_tip(a, DEFAULT_BRANCH);
    let checkout_head = git_stdout(&a.project_repo(), &["rev-parse", "--abbrev-ref", "HEAD"]);

    // When main merges n1's PR, closes n2's and repoints n3
    let merged = world
        .main_calls(
            "work_item_merge",
            json!({ "queue_id": queue_id, "node_id": "n1" }),
        )
        .await;
    let closed = world
        .main_calls(
            "work_item_close",
            json!({ "queue_id": queue_id, "node_id": "n2" }),
        )
        .await;
    let repointed = world
        .main_calls(
            "work_item_repoint",
            json!({ "queue_id": queue_id, "node_id": "n3" }),
        )
        .await;

    // Then each was answered, and GitHub was asked as the project's account to merge #41, close #42
    // and retarget #43 onto the default branch ...
    let merged = merged.assert_answered();
    closed.assert_answered();
    repointed.assert_answered();
    assert_eq!(world.github.merged(), vec![41]);
    assert_eq!(world.github.closed(), vec![42]);
    // ... the merge itself propagated n3 (the engine lands n1, then rebases what sat on it onto the
    // default branch and retargets #43), and the explicit repoint of n3 retargeted it again
    assert_eq!(merged["propagated"][0]["item_id"], json!("n3"), "{merged}");
    assert_eq!(
        world.github.base_changes(),
        vec![
            (43, DEFAULT_BRANCH.to_string()),
            (43, DEFAULT_BRANCH.to_string())
        ]
    );
    assert!(world
        .github
        .clients_built()
        .iter()
        .all(|(repo, token)| repo == REPO && token == PROJECTS_ACCOUNT_TOKEN));
    // ... the plan records n1 merged and n2 closed ...
    assert_eq!(
        (
            phase_of(&a.node_of(&queue_id, "n1")),
            phase_of(&a.node_of(&queue_id, "n2"))
        ),
        (Some("merged".to_string()), Some("closed".to_string()))
    );
    // ... n3's branch was rebased onto the moved base in its own worktree and pushed to the
    // project's remote ...
    assert!(n3.contains(&base_tip), "n3 is rebased onto {base_tip}");
    assert_eq!(world.remote_tip(a, &n3.branch), n3.head());
    // ... and the project's checkout was not switched to any node's branch
    assert_eq!(
        git_stdout(&a.project_repo(), &["rev-parse", "--abbrev-ref", "HEAD"]),
        checkout_head
    );
}

#[tokio::test]
async fn work_item_merge_squashes_by_default_and_reports_the_method() {
    // Given a node with an open PR
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n1", &[])]);
    a.a_node_session(&world.main, &queue_id, "n1", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n1", 41);

    // When it is merged naming no method
    let merged = world
        .main_calls(
            "work_item_merge",
            json!({ "queue_id": queue_id, "node_id": "n1" }),
        )
        .await;

    // Then GitHub was asked to squash it, and the answer names the method
    let merged = merged.assert_answered();
    assert_eq!(
        (world.github.merge_methods(), merged["merge_method"].clone()),
        (vec![(41, "squash".to_string())], json!("squash")),
        "{merged}"
    );
}

#[tokio::test]
async fn work_item_merge_merges_the_way_it_is_told() {
    // Given a node with an open PR
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n1", &[])]);
    a.a_node_session(&world.main, &queue_id, "n1", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n1", 41);

    // When it is merged naming a merge commit
    let merged = world
        .main_calls(
            "work_item_merge",
            json!({ "queue_id": queue_id, "node_id": "n1", "merge_method": "merge" }),
        )
        .await;

    // Then GitHub was asked for a merge commit
    merged.assert_answered();
    assert_eq!(
        world.github.merge_methods(),
        vec![(41, "merge".to_string())]
    );
}

#[tokio::test]
async fn set_parents_rebases_the_node_in_its_own_worktree_and_pushes_to_the_projects_remote() {
    // Given a stack on host-a whose n2 is stacked on n1, each in its own session's worktree, n2
    // with an open PR; the default branch has moved on since they forked
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(
        &world.main,
        vec![planned("n1", &[]), planned("n2", &["n1"])],
    );
    let n1 = a.a_node_session(&world.main, &queue_id, "n1", None).await;
    let n2 = a
        .a_node_session(&world.main, &queue_id, "n2", Some(&n1.branch))
        .await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n2", 42);
    world.the_default_branch_moves_on(a, "base.txt", "moved on\n");
    let base_tip = world.remote_tip(a, DEFAULT_BRANCH);
    let checkout_head = git_stdout(&a.project_repo(), &["rev-parse", "--abbrev-ref", "HEAD"]);

    // When main makes n2 a root
    let moved = world
        .main_calls(
            "work_item_set_parents",
            json!({ "queue_id": queue_id, "node_id": "n2", "parents": [] }),
        )
        .await;

    // Then the plan records n2 as a root ...
    assert_eq!(
        moved.assert_answered(),
        json!({ "node_id": "n2", "parents": [] })
    );
    assert_eq!(a.node_of(&queue_id, "n2").parents, Vec::<String>::new());
    // ... n2's own worktree now holds its branch rebased onto the moved base, its work kept ...
    assert!(n2.contains(&base_tip), "n2 is rebased onto {base_tip}");
    assert!(n2.path.join("n2.txt").exists(), "n2's own commit is kept");
    assert_eq!(n2.status(), "", "n2's worktree is left clean");
    // ... the rebased branch reached the project's remote, `upstream` ...
    assert_eq!(world.remote_tip(a, &n2.branch), n2.head());
    // ... its PR was retargeted onto the default branch ...
    assert_eq!(
        world.github.base_changes(),
        vec![(42, DEFAULT_BRANCH.to_string())]
    );
    // ... and the project's checkout was not switched to n2's branch
    assert_eq!(
        git_stdout(&a.project_repo(), &["rev-parse", "--abbrev-ref", "HEAD"]),
        checkout_head
    );
}

#[tokio::test]
async fn a_node_with_a_dirty_worktree_or_a_running_session_is_refused_untouched() {
    // Given a stack on host-a whose n2 and n3 are stacked on n1: n2's worktree has an uncommitted
    // file, n3's session is running; the default branch has moved on since they forked
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(
        &world.main,
        vec![
            planned("n1", &[]),
            planned("n2", &["n1"]),
            planned("n3", &["n1"]),
        ],
    );
    let n1 = a.a_node_session(&world.main, &queue_id, "n1", None).await;
    let n2 = a
        .a_node_session(&world.main, &queue_id, "n2", Some(&n1.branch))
        .await;
    let n3 = a
        .a_node_session(&world.main, &queue_id, "n3", Some(&n1.branch))
        .await;
    std::fs::write(n2.path.join("work-in-progress.txt"), "not committed\n").unwrap();
    a.session_is_running(&n3.session_id, "claude-cli").await;
    world.the_default_branch_moves_on(a, "base.txt", "moved on\n");
    let (n2_tip, n3_tip) = (n2.head(), n3.head());

    // When main makes n2 a root and repoints n3
    let moving_dirty = world
        .main_calls(
            "work_item_set_parents",
            json!({ "queue_id": queue_id, "node_id": "n2", "parents": [] }),
        )
        .await;
    let repointing_running = world
        .main_calls(
            "work_item_repoint",
            json!({ "queue_id": queue_id, "node_id": "n3" }),
        )
        .await;

    // Then each is refused naming why: n2's uncommitted file, n3's running session ...
    moving_dirty.assert_refused_saying("work-in-progress.txt");
    repointing_running.assert_refused_saying(&n3.session_id);
    // ... neither plan nor branch moved, locally or on the remote ...
    assert_eq!(a.node_of(&queue_id, "n2").parents, vec!["n1".to_string()]);
    assert_eq!((n2.head(), n3.head()), (n2_tip.clone(), n3_tip.clone()));
    assert_eq!(
        (
            world.remote_tip(a, &n2.branch),
            world.remote_tip(a, &n3.branch)
        ),
        (n2_tip, n3_tip)
    );
    // ... n2's uncommitted work is still there, and no PR was retargeted
    assert_eq!(
        std::fs::read_to_string(n2.path.join("work-in-progress.txt")).unwrap(),
        "not committed\n"
    );
    assert_eq!(world.github.base_changes(), Vec::new());
}

#[tokio::test]
async fn resolve_conflicts_with_delegate_asks_the_nodes_session_to_resolve_the_named_paths() {
    // Given a stack on host-a whose n1 changes a file its base also changed, differently; n1's
    // session is running, its agent a recording stand-in
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n1", &[])]);
    let n1 = a.a_node_session(&world.main, &queue_id, "n1", None).await;
    n1.changes_the_conflicting_file();
    world.the_default_branch_moves_on(a, CONFLICTING_FILE, "the base's version\n");
    a.session_is_running(&n1.session_id, "claude-cli").await;
    let agent = RecordingAgent::on_the_main_terminal_of(a, &n1.session_id).await;
    let n1_tip = n1.head();

    // When main asks for n1's conflicts, delegating their resolution
    let resolved = world
        .main_calls(
            "work_item_resolve_conflicts",
            json!({ "queue_id": queue_id, "node_id": "n1", "delegate": true }),
        )
        .await;

    // Then it is answered with the conflicting path ...
    assert_eq!(
        conflicts_in(&resolved.assert_answered()),
        vec![CONFLICTING_FILE.to_string()]
    );
    // ... n1's agent was handed a new turn naming that path ...
    let turn = agent.a_submitted_turn().await;
    assert!(
        turn.contains(CONFLICTING_FILE),
        "the agent's turn names the conflicting path: {turn:?}"
    );
    // ... the plan marks n1 as having conflicts ...
    assert_eq!(
        internal_status_of(&a.node_of(&queue_id, "n1")).as_deref(),
        Some("has-conflicts")
    );
    // ... and the daemon left n1's worktree as it found it
    assert_eq!(n1.head(), n1_tip);
    assert!(
        !n1.has_a_merge_in_progress(),
        "no merge is left in progress"
    );
    assert_eq!(n1.status(), "", "n1's worktree is left clean");
}

#[tokio::test]
async fn resolve_conflicts_with_delegate_resumes_a_stopped_node_session_with_the_message() {
    // Given a stack on host-a whose n1 is a claude-cli session main started and then stopped, its
    // branch changing a file its base also changed, differently
    let world = a_world_resuming_claude().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n1", &[])]);
    let stopped = world.a_stopped_claude_cli_session().await;
    let n1 = a.binds_a_node_to(&world.main, &queue_id, "n1", &stopped, None);
    n1.changes_the_conflicting_file();
    world.the_default_branch_moves_on(a, CONFLICTING_FILE, "the base's version\n");

    // When main asks for n1's conflicts, delegating their resolution
    let resolved = world
        .main_calls(
            "work_item_resolve_conflicts",
            json!({ "queue_id": queue_id, "node_id": "n1", "delegate": true }),
        )
        .await;

    // Then it is answered with the conflicting path ...
    assert_eq!(
        conflicts_in(&resolved.assert_answered()),
        vec![CONFLICTING_FILE.to_string()]
    );
    // ... n1's agent was launched again, resuming its own conversation ...
    let launches = world.claude().launches();
    assert_eq!(launches.len(), 2, "claude's launches: {launches:?}");
    assert!(
        launches[1].contains(&format!("--resume {stopped}")),
        "the second launch resumes the conversation: {}",
        launches[1]
    );
    // ... and its first turn names the conflicting path
    let turn = a_submitted_turn_in(&world.claude().typed()).await;
    assert!(
        turn.contains(CONFLICTING_FILE),
        "the resumed agent's first turn names the conflicting path: {turn:?}"
    );
}

#[tokio::test]
async fn spawn_child_from_main_starts_the_nodes_session_linked_to_main() {
    // Given a stack on host-a with a planned node n1 that owns no branch yet
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned_on("n1", "feature/alpha/n1")]);

    // When main starts n1's session
    let spawned = world
        .main_calls(
            "work_item_spawn_session",
            json!({ "queue_id": queue_id, "node_id": "n1", "session_type": "workspace" }),
        )
        .await;

    // Then it is answered with the new session ...
    let answer = spawned.assert_answered();
    let child = answer["session_id"]
        .as_str()
        .expect("the answer names the started session")
        .to_string();
    // ... which the node is bound to, on its suggested branch ...
    let node = world.until_the_node_is_bound(a, &queue_id, "n1").await;
    assert_eq!(
        (node.session_id.as_deref(), node.branch.as_deref()),
        (Some(child.as_str()), Some("feature/alpha/n1"))
    );
    assert_eq!(
        git_stdout(
            &a.worktree_of(&child),
            &["rev-parse", "--abbrev-ref", "HEAD"]
        ),
        "feature/alpha/n1"
    );
    // ... and which records main as its orchestrator
    assert_eq!(a.orchestrator_of(&child), Some(world.main.clone()));
}

/// The item's files live under the queue owner's own session directory — the same tree
/// `work-queue.yaml` sits in.
fn a_files_store_of(
    host: &Host,
) -> tddy_changeset_format::session_work_queue_files::SessionWorkQueueFiles {
    tddy_changeset_format::session_work_queue_files::SessionWorkQueueFiles::with_fs(
        host.sessions.path().join("sessions"),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    )
}

#[tokio::test]
async fn spawn_child_from_main_materializes_the_items_files_before_its_first_turn() {
    // Given a stack on host-a whose planned node n1 carries a file, stored under main's own
    // session directory on this host
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned_on("n1", "feature/alpha/n1")]);
    a.update_node(&queue_id, "n1", |node| {
        node.files = vec![tddy_core::changeset::WorkItemFile {
            basename: "failure.log".to_string(),
            size_bytes: 14,
        }];
    });
    a_files_store_of(a)
        .store(&world.main, "n1", "failure.log", b"# failure log\n")
        .expect("the item's bytes stored");

    // When main starts n1's session
    let spawned = world
        .main_calls(
            "work_item_spawn_session",
            json!({ "queue_id": queue_id, "node_id": "n1", "session_type": "workspace" }),
        )
        .await;
    let child = spawned.assert_answered()["session_id"]
        .as_str()
        .expect("the answer names the started session")
        .to_string();

    // Then the child holds the item's file among its attachments, materialized before the agent
    // started — in its own artifacts, under the flat name the reference named
    let materialized = unified_session_dir_path(a.sessions.path(), &child)
        .join("artifacts")
        .join("attachments")
        .join("failure.log");
    assert_eq!(
        std::fs::read(&materialized).expect("the item's file materialized into the child"),
        b"# failure log\n".to_vec()
    );
}

#[tokio::test]
async fn the_six_tools_naming_another_hosts_queue_are_decided_there_and_refused_to_a_session_it_only_addresses(
) {
    // Given a queue held by host-b, owned by a session there, whose n1 links main (on host-a, which
    // holds no queue): a queue lives on its owner's host, so main is only addressed by it
    // (`#workqueue` 5/14)
    let world = a_world().await;
    let b = &world.b;
    let queue_id = b.holds_a_stack(
        "owner-on-b",
        vec![planned("n1", &[]), planned("n2", &["n1"])],
    );
    b.update_node(&queue_id, "n1", |node| {
        node.session_id = Some(world.main.clone())
    });
    let on_b = |args: Value| {
        let mut args = args;
        args["queue_id"] = json!(queue_id);
        args["daemon_instance_id"] = json!(HOST_B);
        args
    };

    // When main runs each of the six on that queue, naming host-b
    let mut answers = Vec::new();
    for (tool, args) in [
        ("work_item_merge", json!({ "node_id": "n1" })),
        ("work_item_close", json!({ "node_id": "n1" })),
        ("work_item_repoint", json!({ "node_id": "n2" })),
        (
            "work_item_set_parents",
            json!({ "node_id": "n2", "parents": [] }),
        ),
        ("work_item_resolve_conflicts", json!({ "node_id": "n2" })),
        (
            "work_item_spawn_session",
            json!({ "node_id": "n2", "session_type": "workspace" }),
        ),
    ] {
        answers.push(world.main_calls(tool, on_b(args)).await);
    }

    // Then host-a forwarded every call without deciding it, and host-b refused each one, as only the
    // queue's owner may change it ...
    assert_eq!(
        world
            .peers
            .times_asked(HOST_B, EXEC_TOOL_SERVICE, "ExecuteTool"),
        6
    );
    for answer in &answers {
        answer.assert_refused_saying(&format!(
            "only the session that owns work queue {queue_id} may change it"
        ));
    }
    // ... GitHub was never asked to act, and host-b's queue is as it was
    assert_eq!(
        (world.github.merged(), world.github.closed()),
        (Vec::<u64>::new(), Vec::<u64>::new())
    );
    assert_eq!(b.node_of(&queue_id, "n2").parents, vec!["n1".to_string()]);
}

#[tokio::test]
async fn propagate_rebases_a_node_onto_its_line_parent_and_pushes_with_lease_retargeting_its_pr() {
    // Given a stack on host-a: n2 a root with an open PR, the default branch moved on since it forked
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n2", &[])]);
    let n2 = a.a_node_session(&world.main, &queue_id, "n2", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n2", 42);
    world.the_default_branch_moves_on(a, "base.txt", "moved on\n");
    let base_tip = world.remote_tip(a, DEFAULT_BRANCH);

    // When main propagates n2
    let propagated = world
        .main_calls(
            "work_item_propagate",
            json!({ "queue_id": queue_id, "item_id": "n2" }),
        )
        .await;

    // Then it is answered naming what it took, n2 sits on the moved base in its own worktree and on
    // the remote, and #42's base was retargeted onto the default branch
    let answer = propagated.assert_answered();
    assert_eq!(answer["propagated"], json!(true), "{answer}");
    assert!(n2.contains(&base_tip), "n2 is rebased onto {base_tip}");
    assert_eq!(world.remote_tip(a, &n2.branch), n2.head());
    assert_eq!(
        world.github.base_changes(),
        vec![(42, DEFAULT_BRANCH.to_string())]
    );
}

#[tokio::test]
async fn propagate_refuses_a_dirty_branch_naming_state_and_action_and_force_does_not_override() {
    // Given n2 with an uncommitted file, the default branch moved on
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n2", &[])]);
    let n2 = a.a_node_session(&world.main, &queue_id, "n2", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n2", 42);
    std::fs::write(n2.path.join("work-in-progress.txt"), "not committed\n").unwrap();
    world.the_default_branch_moves_on(a, "base.txt", "moved on\n");
    let tip = n2.head();

    // When main propagates it, plain and forced
    let plain = world
        .main_calls(
            "work_item_propagate",
            json!({ "queue_id": queue_id, "item_id": "n2" }),
        )
        .await;
    let forced = world
        .main_calls(
            "work_item_propagate",
            json!({ "queue_id": queue_id, "item_id": "n2", "force": true }),
        )
        .await;

    // Then both are refused naming the state and the action that fixes it, and nothing moved
    for refused in [&plain, &forced] {
        refused
            .assert_refused_saying("Dirty")
            .assert_refused_saying("commit");
    }
    assert_eq!(n2.head(), tip);
    assert_eq!(world.github.base_changes(), Vec::new());
}

#[tokio::test]
async fn landing_waves_stops_at_the_first_item_whose_conditions_are_not_met_and_names_it() {
    // Given n1 with an open PR and n3 stacked on it, no CI or review facts the daemon can read
    let world = a_world().await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(
        &world.main,
        vec![planned("n1", &[]), planned("n3", &["n1"])],
    );
    a.a_node_session(&world.main, &queue_id, "n1", None).await;
    a.a_node_session(&world.main, &queue_id, "n3", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n1", 41);
    a.node_has_an_open_pr(&world.github, &queue_id, "n3", 43);

    // When main lands wave 1 (the queue records no dependencies, so both items are in it)
    let landed = world
        .main_calls(
            "work_queue_land",
            json!({ "queue_id": queue_id, "from_wave": 1, "to_wave": 1 }),
        )
        .await;

    // Then it stops at n1, naming it and the condition holding it, and merged nothing
    let answer = landed.assert_answered();
    assert_eq!(answer["stopped_at"]["item_id"], json!("n1"), "{answer}");
    assert_eq!(answer["landed"], json!([]), "{answer}");
    assert_eq!(world.github.merged(), Vec::<u64>::new());
}

#[tokio::test]
async fn landing_a_wave_range_the_queue_does_not_have_is_refused() {
    // Given a one-wave queue
    let world = a_world().await;
    let queue_id = world.a.holds_a_stack(&world.main, vec![planned("n1", &[])]);

    // When main lands waves 1 to 3
    let landed = world
        .main_calls(
            "work_queue_land",
            json!({ "queue_id": queue_id, "from_wave": 1, "to_wave": 3 }),
        )
        .await;

    // Then it is refused naming the missing wave
    landed.assert_refused_saying("wave 3 does not exist");
}

// -- the queue's fetch settles its SSH key first (`#key-unlock` 5/7) ---------------------------

/// What the key gate was asked, answering every request with a refusal.
struct ARefusingKeyGate {
    asked: std::sync::Mutex<
        Vec<(
            tddy_ssh_key_api::api::SshDestination,
            tddy_worktree_service_api::api::git_key_gate::KeyAsking,
        )>,
    >,
}

const THE_KEY_REFUSAL: &str =
    "the key /home/ada/.ssh/id_ed25519 has a passphrase and nobody unlocked it: ssh-add /home/ada/.ssh/id_ed25519";

#[async_trait::async_trait]
impl tddy_worktree_service_api::api::git_key_gate::GitKeyGate for ARefusingKeyGate {
    async fn settle(
        &self,
        _os_user: &str,
        destination: &tddy_ssh_key_api::api::SshDestination,
        asking: tddy_worktree_service_api::api::git_key_gate::KeyAsking,
    ) -> Result<(), String> {
        self.asked
            .lock()
            .unwrap()
            .push((destination.clone(), asking));
        Err(THE_KEY_REFUSAL.to_string())
    }
}

#[tokio::test]
async fn the_queue_fetch_asks_the_agents_session_owner() {
    // Given a stack on host-a whose project remote is reached over SSH (rewritten to the bare
    // upstream by a local `insteadOf`), and a key nobody has unlocked
    let gate = Arc::new(ARefusingKeyGate {
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let world = a_world_with_a_key_gate(gate.clone()).await;
    let a = &world.a;
    let ssh_remote = "ssh://git@git.example.com/acme/alpha.git";
    let repo = a.project_repo();
    git(&repo, &["remote", "set-url", PROJECT_REMOTE, ssh_remote]);
    git(
        &repo,
        &[
            "config",
            &format!("url.{}.insteadOf", world.remote_of(a).display()),
            ssh_remote,
        ],
    );
    let queue_id = a.holds_a_stack(
        &world.main,
        vec![planned("n1", &[]), planned("n2", &["n1"])],
    );
    let n1 = a.a_node_session(&world.main, &queue_id, "n1", None).await;
    a.a_node_session(&world.main, &queue_id, "n2", Some(&n1.branch))
        .await;

    // When main's agent moves n2, which fetches the project's remote first
    let moved = world
        .main_calls(
            "work_item_set_parents",
            json!({ "queue_id": queue_id, "node_id": "n2", "parents": [] }),
        )
        .await;

    // Then the gate was asked about the fetch, for the owner of main's session, before git ran,
    // and its refusal is the tool's answer
    assert_eq!(
        gate.asked.lock().unwrap().clone(),
        vec![(
            tddy_ssh_key_api::api::SshDestination::to("git.example.com"),
            tddy_worktree_service_api::api::git_key_gate::KeyAsking::Caller {
                operator: tddy_session_lifecycle::test_util::TEST_USER.to_string(),
                session_id: Some(world.main.clone()),
                operation: tddy_ssh_key_api::api::KeyOperation::Fetch,
                wait: tddy_ssh_key_api::api::PromptWait::MidSession,
            },
        )]
    );
    moved.assert_refused_saying(THE_KEY_REFUSAL);
}

// ── the vault gate (`#vault-prompt` 5/5) ─────────────────────────────────────────────────────
//
// The project reads GitHub with a vault account rather than the host's `gh`; host-a's owner's
// vault holds it but is locked (created, then the daemon restarted). Host-a's vault settle asks
// through the real askpass endpoint into an in-memory prompt registry, which the owner reads and
// answers through the operator prompt store from this machine.
//
// PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md

/// The vault account's token: what the stand-in GitHub must be reached with once the vault opens.
const VAULT_ACCOUNT_TOKEN: &str = "gho_the_vault_account";
const VAULT_ACCOUNT: &str = "acct-ada";
const VAULT_PASSPHRASE: &str = "correct horse battery staple";
const OWNER_LOGIN: &str = tddy_session_lifecycle::test_util::TEST_USER;
/// How long a test waits for a prompt before calling it missing.
const A_PROMPT: Duration = Duration::from_secs(10);

/// Host-a's owner's vault and the operator prompt store they answer it through.
struct TheOwnersVault {
    vaults: Arc<tddy_credentials::SessionVaults>,
    prompts: Arc<tddy_host_service::host_prompts::InMemoryHostPromptRegistry>,
    store: tddy_host_service::service::HostServiceImpl,
    _storage: tempfile::TempDir,
    _keys: tempfile::TempDir,
    _host: tempfile::TempDir,
}

fn the_owners_locked_vault() -> TheOwnersVault {
    use tddy_credentials::{
        AccountId, CredentialRecord, ProviderId, SecretString, SessionVaults, VaultState,
        FIRST_VERSION,
    };
    let storage = tempfile::tempdir().unwrap();
    let keys = tempfile::tempdir().unwrap();
    let host = tempfile::tempdir().unwrap();
    let before_restart =
        SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), storage.path());
    before_restart
        .retain(
            OWNER_LOGIN,
            CredentialRecord {
                provider: ProviderId::new(tddy_accounts_records::PROVIDER_GITHUB),
                account: AccountId::new(VAULT_ACCOUNT),
                label: "ada's account".to_string(),
                secret: SecretString::new(VAULT_ACCOUNT_TOKEN),
                metadata: std::collections::BTreeMap::from([
                    (
                        tddy_accounts_records::META_SUBJECT_ID.to_string(),
                        "101".to_string(),
                    ),
                    (
                        tddy_accounts_records::META_SUBJECT.to_string(),
                        "ada".to_string(),
                    ),
                ]),
                updated_at: 1_700_000_000,
                version: FIRST_VERSION,
            },
        )
        .unwrap();
    before_restart
        .create(OWNER_LOGIN, &SecretString::new(VAULT_PASSPHRASE))
        .unwrap();
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        storage.path(),
    ));
    assert_eq!(vaults.state(OWNER_LOGIN), VaultState::Locked);
    let prompts = Arc::new(tddy_host_service::host_prompts::InMemoryHostPromptRegistry::new());
    let callers: tddy_daemon_kernel::SessionCallerResolver = Arc::new(|token: &str| {
        (token == TEST_TOKEN).then(|| tddy_daemon_kernel::SessionCaller {
            login: OWNER_LOGIN.to_string(),
            principal: tddy_daemon_kernel::CallerPrincipal::Operator,
        })
    });
    let store = tddy_host_service::service::HostServiceImpl::new(
        tddy_host_service::test_util::test_config(),
        host.path(),
        Arc::new(|token: &str| (token == TEST_TOKEN).then(|| OWNER_LOGIN.to_string())),
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(prompts.clone());
    TheOwnersVault {
        vaults,
        prompts,
        store,
        _storage: storage,
        _keys: keys,
        _host: host,
    }
}

impl TheOwnersVault {
    /// The settle host-a installs: these vaults, asking through the askpass endpoint.
    fn settle(&self) -> tddy_agent_launch::session_vault_settle::SessionVaultSettle {
        let endpoint = tddy_host_service::askpass::AskpassEndpoint::new(
            self.prompts.clone(),
            Arc::new(tddy_host_service::host_keypair::FileHostKeypair::with_fs(
                self._keys.path(),
                tddy_fs_testing::disk_fs(),
            )),
        );
        let gate = tddy_accounts::DaemonVaultGate::new(
            self.vaults.clone(),
            Arc::new(tddy_credentials::UnlockThrottle::default()),
            HOST_A,
        );
        tddy_agent_launch::session_vault_settle::SessionVaultSettle::new(
            Arc::new(gate),
            Some(Arc::new(endpoint)),
        )
    }

    fn waiting_on_the_owner(&self) -> usize {
        use tddy_host_service::host_prompts::HostPromptRegistry as _;
        self.prompts
            .pending(OWNER_LOGIN, tddy_host_service::host_registry::now_unix_ms())
            .len()
    }

    /// The owner waits for the next vault prompt and types the vault's passphrase into it.
    /// Answers the prompt they answered.
    async fn the_owner_unlocks_when_asked(
        &self,
    ) -> tddy_service::proto::operator_prompts::OperatorPrompt {
        use futures_util::StreamExt as _;
        use tddy_service::proto::operator_prompts::operator_prompt_update::Update;
        use tddy_service::proto::operator_prompts::{
            AnswerOperatorPromptRequest, OperatorPromptService as _, StreamOperatorPromptsRequest,
        };
        let from_this_machine = || {
            tddy_rpc::RequestMetadata::over_http_from(
                "127.0.0.1:51234".parse::<std::net::SocketAddr>().unwrap(),
                false,
            )
        };
        let mut feed = self
            .store
            .stream_operator_prompts(Request::with_metadata(
                StreamOperatorPromptsRequest {
                    session_token: TEST_TOKEN.to_string(),
                },
                from_this_machine(),
            ))
            .await
            .expect("the owner reads their own prompts")
            .into_inner();
        let prompt = tokio::time::timeout(A_PROMPT, async {
            loop {
                let update = feed
                    .next()
                    .await
                    .expect("the feed stays open")
                    .expect("an update");
                if let Some(Update::Issued(prompt)) = update.update {
                    return prompt;
                }
            }
        })
        .await
        .expect("the tool raised a vault prompt");
        let answer = self
            .store
            .answer_operator_prompt(Request::with_metadata(
                AnswerOperatorPromptRequest {
                    session_token: TEST_TOKEN.to_string(),
                    daemon_instance_id: prompt.daemon_instance_id.clone(),
                    prompt_id: prompt.prompt_id.clone(),
                    answer: VAULT_PASSPHRASE.as_bytes().to_vec(),
                },
                from_this_machine(),
            ))
            .await
            .expect("an answer from this machine is taken")
            .into_inner();
        assert!(answer.accepted, "{}", answer.rejection_reason);
        prompt
    }
}

/// [`a_world`] whose host-a reads the project's GitHub account from its owner's locked vault and
/// settles it through `vault`.
async fn a_world_whose_projects_account_is_in_a_locked_vault(vault: &TheOwnersVault) -> World {
    let (gh_dir, gh) = a_gh_answering_the_projects_account();
    let peers = Arc::new(InProcessPeers::default());
    let a = support::a_host_as_current_user_with_gh_and_vault_settle_at(
        HOST_A,
        &peers,
        &gh,
        vault.vaults.clone(),
        vault.settle(),
    );
    let b = a_host_as_current_user_with_gh_at(HOST_B, &peers, &gh);
    let world = a_world_of(a, b, peers, gh_dir, None).await;
    world.a.edit_project_row(|row| {
        row.local_gh = false;
        row.accounts = vec![tddy_projects::project_storage::AccountAssignment {
            provider: tddy_accounts_records::PROVIDER_GITHUB.to_string(),
            account_id: VAULT_ACCOUNT.to_string(),
        }];
    });
    world
}

#[tokio::test]
async fn a_work_item_git_tool_waits_for_the_vault_and_then_proceeds() {
    // Given a stack on host-a whose n1 has an open PR, the project's GitHub account in its owner's
    // vault, which is locked
    let vault = the_owners_locked_vault();
    let world = a_world_whose_projects_account_is_in_a_locked_vault(&vault).await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n1", &[])]);
    a.a_node_session(&world.main, &queue_id, "n1", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n1", 41);

    // When main merges n1's PR, and its owner types the vault's passphrase when asked
    let (merged, prompt) = tokio::join!(
        world.main_calls(
            "work_item_merge",
            json!({ "queue_id": queue_id, "node_id": "n1" }),
        ),
        vault.the_owner_unlocks_when_asked(),
    );

    // Then the owner was asked in main's inbox, about a work-item git tool, and the merge went on
    // once the vault opened: GitHub merged #41, reached as the vault's account
    merged.assert_answered();
    assert_eq!(
        (
            tddy_service::proto::host::HostPromptOperation::try_from(prompt.operation),
            prompt.session_id.as_str(),
            world.github.merged(),
            vault.waiting_on_the_owner(),
        ),
        (
            Ok(tddy_service::proto::host::HostPromptOperation::VaultWorkItemGit),
            world.main.as_str(),
            vec![41],
            0,
        )
    );
    assert!(world
        .github
        .clients_built()
        .iter()
        .all(|(repo, token)| repo == REPO && token == VAULT_ACCOUNT_TOKEN));
}

#[tokio::test]
async fn a_work_queue_tool_waits_for_the_vault_and_then_proceeds() {
    // Given a stack on host-a whose n2 has an open PR and is behind the moved default branch, the
    // project's GitHub account in its owner's vault, which is locked
    let vault = the_owners_locked_vault();
    let world = a_world_whose_projects_account_is_in_a_locked_vault(&vault).await;
    let a = &world.a;
    let queue_id = a.holds_a_stack(&world.main, vec![planned("n2", &[])]);
    let n2 = a.a_node_session(&world.main, &queue_id, "n2", None).await;
    a.node_has_an_open_pr(&world.github, &queue_id, "n2", 42);
    world.the_default_branch_moves_on(a, "base.txt", "moved on\n");
    let base_tip = world.remote_tip(a, DEFAULT_BRANCH);

    // When main first lists its queues — which reaches no GitHub — and then propagates n2, its
    // owner typing the vault's passphrase when asked
    let listed = world.main_calls("work_queue_list", json!({})).await;
    let asked_by_the_list = vault.waiting_on_the_owner();
    let (propagated, prompt) = tokio::join!(
        world.main_calls(
            "work_item_propagate",
            json!({ "queue_id": queue_id, "item_id": "n2" }),
        ),
        vault.the_owner_unlocks_when_asked(),
    );

    // Then the list asked nobody; the propagation asked the owner in main's inbox, about a
    // work-queue tool, and went on once the vault opened: n2 sits on the moved base, and #42 was
    // retargeted as the vault's account
    listed.assert_answered();
    propagated.assert_answered();
    assert_eq!(
        (
            asked_by_the_list,
            tddy_service::proto::host::HostPromptOperation::try_from(prompt.operation),
            prompt.session_id.as_str(),
            world.github.base_changes(),
        ),
        (
            0,
            Ok(tddy_service::proto::host::HostPromptOperation::VaultWorkQueue),
            world.main.as_str(),
            vec![(42, DEFAULT_BRANCH.to_string())],
        )
    );
    assert!(n2.contains(&base_tip), "n2 is rebased onto {base_tip}");
    assert!(world
        .github
        .clients_built()
        .iter()
        .all(|(repo, token)| repo == REPO && token == VAULT_ACCOUNT_TOKEN));
}
