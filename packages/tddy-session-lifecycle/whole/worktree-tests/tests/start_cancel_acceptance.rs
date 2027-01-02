//! Acceptance: a streamed session start runs as a task, names it first, and cancelling that task ends
//! the start CANCELLED — its clone stopped, nothing left behind.
//!
//! A held clone uses the host's [`ProjectCloner`](tddy_agent_launch::project_cloner::ProjectCloner)
//! port (waiting until cancelled), and a held worktree cut uses the host's
//! [`WorktreeCut`](tddy_session_split::worktree_cut::WorktreeCut) port (cutting a real worktree on
//! `tddy-git-stub`, leaving an untracked file in it, and waiting until released) — no network
//! hangs, no git hooks and no sleeps.
//!
//! Feature docs: docs/ft/daemon/background-tasks.md (§ Session starts run as tasks)

#[path = "real_worktrees/mod.rs"]
mod real_worktrees;

use real_worktrees::with_real_worktrees;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{Stream, StreamExt};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_host_service::ssh_agent::AgentSocketResolver;
use tddy_rpc::{Code, Request, Status};
use tddy_service::proto::session::start_session_event::Event as StartEvent;
use tddy_service::proto::session::{
    DismissSessionStartRequest, ListSessionsRequest, SessionService as SessionServiceTrait,
    SessionStartEntry, SessionStartState, StartSessionEvent, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::service_util::set_agent_sockets;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "start-cancel-token";
const PROJECT: &str = "start-cancel-project";

fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

fn a_config_for_the_current_user() -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().expect("a config directory");
    let user = current_os_user();
    let yaml = "";
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, yaml).expect("write the config");
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    (
        dir,
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("the config parses"),
    )
}

fn a_session_host(config: DaemonConfig, sessions_base: PathBuf) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == VALID_TOKEN).then(|| user.clone()));
    with_real_worktrees(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            tddy_data_dir,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
            tddy_session_lifecycle::test_util::coding_agents_with_binaries(
                &tddy_fs_testing::disk_fs(),
                tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
                &[("claude", Path::new("/bin/cat"))],
            ),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_files(Arc::new(
            tddy_session_lifecycle::test_util::NoContextDocuments,
        ))
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    )
}

/// A [`ProjectCloner`] that reports it began and blocks until the start's token is cancelled.
struct HoldingProjectCloner {
    began_tx: tokio::sync::watch::Sender<bool>,
}

impl HoldingProjectCloner {
    fn new() -> Self {
        let (began_tx, _) = tokio::sync::watch::channel(false);
        Self { began_tx }
    }
}

impl tddy_agent_launch::project_cloner::ProjectCloner for HoldingProjectCloner {
    fn clone_repo(
        &self,
        _git_url: &str,
        _dest: &Path,
        _env: &BTreeMap<String, String>,
        cancel: &tokio_util::sync::CancellationToken,
        _on_progress: &mut dyn FnMut(tddy_spawn::git_progress::GitProgress),
    ) -> Result<(), String> {
        self.began_tx.send_replace(true);
        tokio::runtime::Handle::current().block_on(cancel.cancelled());
        Err("clone cancelled".to_string())
    }
}

/// A daemon whose project must be cloned from `git_url` into `<sessions>/repos/<project>`.
struct ADaemon {
    service: DaemonSessionHost,
    working_copy: PathBuf,
    sessions: tempfile::TempDir,
    cloner: Arc<HoldingProjectCloner>,
    _config: tempfile::TempDir,
}

impl ADaemon {
    async fn wait_for_clone_began(&self) {
        let mut rx = self.cloner.began_tx.subscribe();
        tokio::time::timeout(Duration::from_secs(30), rx.wait_for(|began| *began))
            .await
            .expect("the clone begins within 30 s")
            .expect("the clone gate stays open");
    }
}

/// An OS user with no ssh-agent: the lookup a daemon installs, which a clone over SSH asks.
struct NoSshAgent;

impl AgentSocketResolver for NoSshAgent {
    fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
        Ok(None)
    }
}

fn a_daemon_cloning_from(git_url: &str) -> ADaemon {
    set_agent_sockets(Arc::new(NoSshAgent));
    let sessions = tempfile::tempdir().expect("a sessions directory");
    let working_copy = sessions.path().join("repos").join(PROJECT);
    let projects = sessions.path().join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT}\n    name: start-cancel\n    git_url: \"{git_url}\"\n    main_repo_path: {}\n",
            working_copy.display()
        ),
    )
    .unwrap();
    let (config_dir, config) = a_config_for_the_current_user();
    let cloner = Arc::new(HoldingProjectCloner::new());
    ADaemon {
        service: a_session_host(config, sessions.path().to_path_buf())
            .with_project_cloner(Arc::clone(&cloner) as _),
        working_copy,
        sessions,
        cloner,
        _config: config_dir,
    }
}

/// Cuts a real worktree on `tddy-git-stub`, leaves an untracked file in it (as an agent would,
/// making `git worktree remove` require `--force`), signals that the cut began, and waits for
/// release.
struct SlowWorktreeCut {
    began_tx: tokio::sync::watch::Sender<bool>,
    release_tx: tokio::sync::watch::Sender<bool>,
}

impl SlowWorktreeCut {
    fn new() -> Self {
        let (began_tx, _) = tokio::sync::watch::channel(false);
        let (release_tx, _) = tokio::sync::watch::channel(false);
        Self {
            began_tx,
            release_tx,
        }
    }
}

#[async_trait::async_trait]
impl tddy_session_split::worktree_cut::WorktreeCut for SlowWorktreeCut {
    async fn cut(
        &self,
        timeout: Duration,
        op_label: &'static str,
        repo_root: &Path,
        session_dir: &Path,
        base_ref: Option<String>,
        os_user: &str,
    ) -> Result<PathBuf, Status> {
        let wt = tddy_session_split::service_util::create_session_worktree(
            tddy_session_split::service_util::WorktreePorts {
                git: &tddy_workspace_bins::git_stub::git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                host_git: &(std::sync::Arc::new(tddy_git::GitCli) as _),
            },
            timeout,
            op_label,
            repo_root,
            session_dir,
            base_ref,
            os_user,
        )
        .await?;
        std::fs::write(wt.join("scratch-the-agent-left"), "").expect("write scratch file");
        self.began_tx.send_replace(true);
        let mut rx = self.release_tx.subscribe();
        let _ = rx.wait_for(|released| *released).await;
        Ok(wt)
    }
}

/// A daemon whose project is already on disk, with a held worktree cut.
struct ADaemonWithASlowCut {
    service: DaemonSessionHost,
    repo: tempfile::TempDir,
    cut_gate: Arc<SlowWorktreeCut>,
    sessions: tempfile::TempDir,
    _config: tempfile::TempDir,
}

impl ADaemonWithASlowCut {
    async fn wait_for_cut_began(&self) {
        let mut rx = self.cut_gate.began_tx.subscribe();
        tokio::time::timeout(Duration::from_secs(30), rx.wait_for(|began| *began))
            .await
            .expect("the cut begins within 30 s")
            .expect("the cut gate stays open");
    }

    fn release_cut(&self) {
        self.cut_gate.release_tx.send_replace(true);
    }
}

impl Drop for ADaemonWithASlowCut {
    fn drop(&mut self) {
        self.cut_gate.release_tx.send_replace(true);
    }
}

fn a_daemon_whose_worktree_cut_is_slow() -> ADaemonWithASlowCut {
    let repo = tempfile::tempdir().expect("a repository directory");
    a_repository_whose_origin_is_itself(repo.path());
    let sessions = tempfile::tempdir().expect("a sessions directory");
    let projects = sessions.path().join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT}\n    name: start-cancel\n    git_url: \"\"\n    main_repo_path: {}\n",
            repo.path().display()
        ),
    )
    .unwrap();
    let (config_dir, config) = a_config_for_the_current_user();
    let cut_gate = Arc::new(SlowWorktreeCut::new());
    ADaemonWithASlowCut {
        service: a_session_host(config, sessions.path().to_path_buf())
            .with_worktree_cut(Arc::clone(&cut_gate) as _),
        repo,
        cut_gate,
        sessions,
        _config: config_dir,
    }
}

fn a_repository_whose_origin_is_itself(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.email", "t@e.st"]);
    git(dir, &["config", "user.name", "t"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(
        dir,
        &["remote", "add", "origin", dir.to_str().expect("UTF-8")],
    );
    git(dir, &["push", "-q", "-u", "origin", "main"]);
}

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("git {args:?} in {cwd:?}: {err}"));
    assert!(out.status.success(), "git {args:?} failed in {cwd:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn worktrees_of(repo: &Path) -> Vec<String> {
    git(repo, &["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|line| line.strip_prefix("worktree ").map(str::to_string))
        .collect()
}

async fn the_task_it_named(
    stream: &mut (impl Stream<Item = Result<StartSessionEvent, Status>> + Unpin),
) -> String {
    match next_event(stream)
        .await
        .expect("a first event")
        .expect("not an error")
        .event
    {
        Some(StartEvent::Started(started)) => started.task_id,
        other => panic!("the first event names the task: {other:?}"),
    }
}

async fn how_it_ended(
    stream: &mut (impl Stream<Item = Result<StartSessionEvent, Status>> + Unpin),
) -> Status {
    let mut ended = None;
    while let Some(item) = next_event(stream).await {
        match item {
            Err(status) => ended = Some(status),
            Ok(StartSessionEvent {
                event: Some(StartEvent::Result(result)),
            }) => panic!("a cancelled start answers no result: {result:?}"),
            Ok(_) => {}
        }
    }
    ended.expect("a cancelled start ends with a status")
}

fn a_claude_cli_start() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        project_id: PROJECT.to_string(),
        session_type: "claude-cli".to_string(),
        model: "claude-opus-4-8".to_string(),
        ..Default::default()
    }
}

async fn next_event(
    stream: &mut (impl Stream<Item = Result<StartSessionEvent, Status>> + Unpin),
) -> Option<Result<StartSessionEvent, Status>> {
    tokio::time::timeout(Duration::from_secs(30), stream.next())
        .await
        .expect("an event within 30 s")
}

fn entries_under(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_streamed_start_names_its_task_first() {
    // Given — a start that will hang in its clone
    let daemon = a_daemon_cloning_from("ssh://git@192.0.2.1/nobody/nothing.git");

    // When
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(a_claude_cli_start()))
        .await
        .expect("the start is accepted")
        .into_inner();
    let first = next_event(&mut stream)
        .await
        .expect("a first event")
        .expect("not an error");

    // Then
    assert!(
        matches!(&first.event, Some(StartEvent::Started(started)) if !started.task_id.is_empty()),
        "the first event names the task the start runs as: {first:?}"
    );

    // Cleanup: the clone is stopped here, so the runtime does not wait out ssh's connect timeout.
    if let Some(StartEvent::Started(started)) = first.event {
        daemon
            .service
            .task_registry()
            .cancel_task(&tddy_task_api::api::TaskId(started.task_id))
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_a_start_that_is_cloning_ends_it_cancelled_and_leaves_no_repository() {
    // Given — a start whose clone is held in flight
    let daemon = a_daemon_cloning_from("https://192.0.2.1/nobody/nothing.git");
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(a_claude_cli_start()))
        .await
        .expect("the start is accepted")
        .into_inner();
    let task_id = the_task_it_named(&mut stream).await;
    daemon.wait_for_clone_began().await;
    let cancelled_at = Instant::now();

    // When
    assert!(
        daemon
            .service
            .task_registry()
            .cancel_task(&tddy_task_api::api::TaskId(task_id))
            .await,
        "the start's task is cancellable"
    );
    let status = how_it_ended(&mut stream).await;

    // Then — cancelled promptly, and nothing of the clone or the session is left
    assert_eq!(status.code, Code::Cancelled, "ended CANCELLED: {status:?}");
    assert!(
        cancelled_at.elapsed() < Duration::from_secs(10),
        "it ended when cancelled, not when ssh gave up: {:?}",
        cancelled_at.elapsed()
    );
    assert!(!daemon.working_copy.exists(), "no repository left behind");
    assert!(
        entries_under(daemon.working_copy.parent().unwrap())
            .iter()
            .all(|name| !name.contains("partial")),
        "no partial clone left behind"
    );
    assert!(
        entries_under(&daemon.sessions.path().join("sessions")).is_empty(),
        "no session directory left behind"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_during_the_worktree_cut_leaves_no_session_directory_or_worktree() {
    // Given — a start whose worktree is being cut
    let daemon = a_daemon_whose_worktree_cut_is_slow();
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(a_claude_cli_start()))
        .await
        .expect("the start is accepted")
        .into_inner();
    let task_id = the_task_it_named(&mut stream).await;
    daemon.wait_for_cut_began().await;

    // When
    assert!(
        daemon
            .service
            .task_registry()
            .cancel_task(&tddy_task_api::api::TaskId(task_id))
            .await,
        "the start's task is cancellable"
    );
    daemon.release_cut();
    let status = how_it_ended(&mut stream).await;

    // Then — cancelled, and neither the session nor its worktree survived it
    assert_eq!(status.code, Code::Cancelled, "ended CANCELLED: {status:?}");
    assert!(
        entries_under(&daemon.sessions.path().join("sessions")).is_empty(),
        "no session directory left behind"
    );
    assert_eq!(
        worktrees_of(daemon.repo.path()).len(),
        1,
        "no worktree left behind beside the main checkout:\n{}",
        git(daemon.repo.path(), &["worktree", "list", "--porcelain"])
    );
}

/// Waits until the start's task has ended: its stream ends just before it does.
async fn the_task_ends(service: &DaemonSessionHost, task_id: &str) {
    let task = service
        .task_registry()
        .get_by_str(task_id)
        .await
        .expect("the start's task is registered");
    let mut status = task.status_watch();
    tokio::time::timeout(Duration::from_secs(30), async {
        while !status.borrow().is_terminal() {
            status.changed().await.expect("status channel open");
        }
    })
    .await
    .expect("the start's task ends within 30 s");
}

/// The start of `task_id` as `ListSessions` lists it, if it does.
async fn the_listed_start(service: &DaemonSessionHost, task_id: &str) -> Option<SessionStartEntry> {
    service
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: VALID_TOKEN.to_string(),
            include_peers: false,
            include_starts: true,
        }))
        .await
        .expect("ListSessions is served")
        .into_inner()
        .starts
        .into_iter()
        .find(|start| start.task_id == task_id)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_start_stays_listed_as_cancelled_until_dismissed() {
    // Given — a start cancelled while its worktree is being cut
    let daemon = a_daemon_whose_worktree_cut_is_slow();
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(a_claude_cli_start()))
        .await
        .expect("the start is accepted")
        .into_inner();
    let task_id = the_task_it_named(&mut stream).await;
    daemon.wait_for_cut_began().await;
    daemon
        .service
        .task_registry()
        .cancel_task(&tddy_task_api::api::TaskId(task_id.clone()))
        .await;
    daemon.release_cut();
    how_it_ended(&mut stream).await;
    the_task_ends(&daemon.service, &task_id).await;

    // When — the caller lists, dismisses it, and lists again
    let before = the_listed_start(&daemon.service, &task_id).await;
    daemon
        .service
        .dismiss_session_start(Request::direct(DismissSessionStartRequest {
            session_token: VALID_TOKEN.to_string(),
            task_id: task_id.clone(),
        }))
        .await
        .expect("an ended start is dismissed");
    let after = the_listed_start(&daemon.service, &task_id).await;

    // Then — it was listed cancelled, with no error, and is gone once dismissed
    assert_eq!(
        (before.map(|start| (start.state, start.error)), after),
        (
            Some((
                SessionStartState::SessionStartCancelled as i32,
                String::new()
            )),
            None
        )
    );
}

fn local_branches(repo: &Path) -> Vec<String> {
    git(
        repo,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads/"],
    )
    .lines()
    .map(str::to_string)
    .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_during_the_worktree_cut_deletes_the_branch_it_cut() {
    // Given — a start whose worktree is being cut for a branch the start creates
    let daemon = a_daemon_whose_worktree_cut_is_slow();
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(a_claude_cli_start()))
        .await
        .expect("the start is accepted")
        .into_inner();
    let task_id = the_task_it_named(&mut stream).await;
    daemon.wait_for_cut_began().await;

    // When
    assert!(
        daemon
            .service
            .task_registry()
            .cancel_task(&tddy_task_api::api::TaskId(task_id))
            .await,
        "the start's task is cancellable"
    );
    daemon.release_cut();
    let status = how_it_ended(&mut stream).await;

    // Then — cancelled, and the branch the cut created is gone with its worktree
    assert_eq!(status.code, Code::Cancelled, "ended CANCELLED: {status:?}");
    assert_eq!(
        local_branches(daemon.repo.path()),
        vec!["main".to_string()],
        "the cancelled start's branch is deleted"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_a_start_on_a_selected_branch_keeps_that_branch() {
    // Given — an existing branch the start is asked to work on, and its worktree cut held
    let daemon = a_daemon_whose_worktree_cut_is_slow();
    git(daemon.repo.path(), &["branch", "feature/keep"]);
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(StartSessionRequest {
            branch_worktree_intent: "work_on_selected_branch".to_string(),
            selected_branch_to_work_on: "feature/keep".to_string(),
            ..a_claude_cli_start()
        }))
        .await
        .expect("the start is accepted")
        .into_inner();
    let task_id = the_task_it_named(&mut stream).await;
    daemon.wait_for_cut_began().await;

    // When
    assert!(
        daemon
            .service
            .task_registry()
            .cancel_task(&tddy_task_api::api::TaskId(task_id))
            .await,
        "the start's task is cancellable"
    );
    daemon.release_cut();
    let status = how_it_ended(&mut stream).await;

    // Then — cancelled, its session gone, and the branch it worked on is still there
    assert_eq!(status.code, Code::Cancelled, "ended CANCELLED: {status:?}");
    assert!(
        entries_under(&daemon.sessions.path().join("sessions")).is_empty(),
        "no session directory left behind"
    );
    assert_eq!(
        local_branches(daemon.repo.path()),
        vec!["feature/keep".to_string(), "main".to_string()],
        "a branch the start did not cut is never deleted"
    );
}
