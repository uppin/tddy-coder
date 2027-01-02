//! Acceptance: `ListSessions` with `include_starts` lists a session's start beside the sessions
//! (`#start-tab` 3/8) — while it runs, with its project, agent and latest log line; a succeeded one
//! only until its session is listed; a failed one, with its error, and a cancelled one, until
//! `DismissSessionStart` removes it. Dismissing is refused for a running start, another user's
//! start, and an unknown task.
//!
//! The daemon runs in-process (`DaemonSessionHost`, claude-cli with `/bin/cat` as its binary). A
//! failing clone needs no fake: the project's URL is a `file://` path that does not exist. A start
//! is held mid-way by an injected [`WorktreeCut`](tddy_session_split::worktree_cut::WorktreeCut)
//! port, which says it began on a watch channel and waits for the test's release — no hooks or
//! sleeps.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-list-starts.md

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use pretty_assertions::assert_eq;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::{Code, Request, Status};
use tddy_service_interface::proto::session::start_session_event::Event as StartEvent;
use tddy_service_interface::proto::session::{
    DismissSessionStartRequest, ListSessionsRequest, ListSessionsResponse,
    SessionService as SessionServiceTrait, SessionStartEntry, SessionStartState, StartSessionEvent,
    StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_task_api::api::{TaskHandle, TaskId};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "list-starts-token";
/// A token of another OS user of the same daemon.
const ANOTHER_USERS_TOKEN: &str = "list-starts-other-token";
const ANOTHER_OS_USER: &str = "someone-else";
const PROJECT: &str = "list-starts-project";
const AN_EVENT_IS_DUE_WITHIN: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------------------------
// A daemon

fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

fn a_config_for_the_current_user() -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().expect("a config directory");
    let user = current_os_user();
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, "").expect("write the config");
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .expect("write the users");
    (
        dir,
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("the config parses"),
    )
}

/// The host of this suite. A start cancelled after its session was made is undone by deleting that
/// session and its worktree, so it removes worktrees.
fn a_session_host(config: DaemonConfig, sessions_base: PathBuf) -> DaemonSessionHost {
    a_session_host_that_removes_no_worktree(config, sessions_base).with_host_worktrees(Arc::new(
        tddy_worktree_service::host_worktrees::GitHostWorktrees,
    ))
}

fn a_session_host_that_removes_no_worktree(
    config: DaemonConfig,
    sessions_base: PathBuf,
) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user = current_os_user();
    let user_resolver: UserResolver = Arc::new(move |token| match token {
        VALID_TOKEN => Some(user.clone()),
        ANOTHER_USERS_TOKEN => Some(ANOTHER_OS_USER.to_string()),
        _ => None,
    });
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
    .with_session_files(std::sync::Arc::new(
        tddy_session_lifecycle::test_util::NoContextDocuments,
    ))
    .with_host_git(tddy_git_testing::repo_git())
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
}

struct ADaemon {
    service: DaemonSessionHost,
    _repo: Option<tempfile::TempDir>,
    _sessions: tempfile::TempDir,
    _config: tempfile::TempDir,
}

/// A daemon whose project is on disk, at a repository whose origin is itself.
fn a_daemon_with_a_project() -> ADaemon {
    let repo = tempfile::tempdir().expect("a repository directory");
    a_repository_whose_origin_is_itself(repo.path());
    a_daemon_registering(
        &format!(
            "    git_url: \"\"\n    main_repo_path: {}\n",
            repo.path().display()
        ),
        Some(repo),
    )
}

/// A daemon whose project must first be cloned from `git_url`.
fn a_daemon_cloning_from(git_url: &str) -> ADaemon {
    let sessions_hint = tempfile::tempdir().expect("a working-copy directory");
    let working_copy = sessions_hint.path().join(PROJECT);
    a_daemon_registering(
        &format!(
            "    git_url: \"{git_url}\"\n    main_repo_path: {}\n",
            working_copy.display()
        ),
        Some(sessions_hint),
    )
}

fn a_daemon_registering(project_fields: &str, repo: Option<tempfile::TempDir>) -> ADaemon {
    a_daemon_on(a_session_host, project_fields, repo)
}

fn a_daemon_on(
    host: fn(DaemonConfig, PathBuf) -> DaemonSessionHost,
    project_fields: &str,
    repo: Option<tempfile::TempDir>,
) -> ADaemon {
    let sessions = tempfile::tempdir().expect("a sessions directory");
    let projects = sessions.path().join("projects");
    std::fs::create_dir_all(&projects).expect("the projects directory");
    std::fs::write(
        projects.join("projects.yaml"),
        format!("projects:\n  - project_id: {PROJECT}\n    name: list-starts\n{project_fields}"),
    )
    .expect("register the project");
    let (config_dir, config) = a_config_for_the_current_user();
    ADaemon {
        service: host(config, sessions.path().to_path_buf()),
        _repo: repo,
        _sessions: sessions,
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

struct HeldWorktreeCut {
    began_tx: tokio::sync::watch::Sender<bool>,
    release_tx: tokio::sync::watch::Sender<bool>,
}

impl HeldWorktreeCut {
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
impl tddy_session_split::worktree_cut::WorktreeCut for HeldWorktreeCut {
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
                host_git: &tddy_git_testing::repo_git(),
            },
            timeout,
            op_label,
            repo_root,
            session_dir,
            base_ref,
            os_user,
        )
        .await?;
        self.began_tx.send_replace(true);
        let mut rx = self.release_tx.subscribe();
        let _ = rx.wait_for(|released| *released).await;
        Ok(wt)
    }
}

/// A daemon whose host holds every start at its worktree cut until released.
fn a_daemon_holding_starts_at_the_cut() -> ADaemonHoldingItsCut {
    holding_starts_at_the_cut(a_session_host)
}

fn holding_starts_at_the_cut(
    host: fn(DaemonConfig, PathBuf) -> DaemonSessionHost,
) -> ADaemonHoldingItsCut {
    let repo = tempfile::tempdir().expect("a repository directory");
    a_repository_whose_origin_is_itself(repo.path());
    let gate = Arc::new(HeldWorktreeCut::new());
    let mut daemon = a_daemon_on(
        host,
        &format!(
            "    git_url: \"\"\n    main_repo_path: {}\n",
            repo.path().display()
        ),
        Some(repo),
    );
    daemon.service = daemon.service.with_worktree_cut(Arc::clone(&gate) as _);
    ADaemonHoldingItsCut { daemon, gate }
}

struct ADaemonHoldingItsCut {
    daemon: ADaemon,
    gate: Arc<HeldWorktreeCut>,
}

impl ADaemonHoldingItsCut {
    /// Waits until a start is held at its cut.
    async fn a_start_is_held(&self) {
        let mut rx = self.gate.began_tx.subscribe();
        tokio::time::timeout(AN_EVENT_IS_DUE_WITHIN, rx.wait_for(|began| *began))
            .await
            .expect("a start reaches its cut within the wait")
            .expect("the cut gate stays open");
    }

    /// Lets the held start go on.
    async fn releases_it(&self) {
        self.gate.release_tx.send_replace(true);
    }
}

impl Drop for ADaemonHoldingItsCut {
    /// A test that failed while a start was held must not leave its cut waiting forever.
    fn drop(&mut self) {
        self.gate.release_tx.send_replace(true);
    }
}

fn git(cwd: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .status()
        .unwrap_or_else(|err| panic!("git {args:?} in {cwd:?}: {err}"));
    assert!(status.success(), "git {args:?} failed in {cwd:?}");
}

// ---------------------------------------------------------------------------------------------
// Starts, lists and dismissals

fn a_claude_cli_start() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        project_id: PROJECT.to_string(),
        session_type: "claude-cli".to_string(),
        model: "claude-opus-4-8".to_string(),
        ..Default::default()
    }
}

type StartStream = std::pin::Pin<Box<dyn Stream<Item = Result<StartSessionEvent, Status>> + Send>>;

/// A streamed start, once it has named its task.
async fn a_start_naming_its_task(service: &DaemonSessionHost) -> (StartStream, String) {
    let mut stream: StartStream = Box::pin(
        service
            .stream_start_session(Request::direct(a_claude_cli_start()))
            .await
            .expect("the start is accepted")
            .into_inner(),
    );
    match next_event(&mut stream)
        .await
        .expect("a first event")
        .expect("not an error")
        .event
    {
        Some(StartEvent::Started(started)) => (stream, started.task_id),
        other => panic!("the first event names the task: {other:?}"),
    }
}

/// Reads `stream` to its end: the session its result named, or how it failed.
async fn how_it_ends(stream: &mut StartStream) -> Result<String, Status> {
    let mut ended = Err(Status::internal("the stream ended without a result"));
    while let Some(item) = next_event(stream).await {
        match item {
            Ok(StartSessionEvent {
                event: Some(StartEvent::Result(result)),
            }) => ended = Ok(result.session_id),
            Ok(_) => {}
            Err(status) => ended = Err(status),
        }
    }
    ended
}

async fn next_event(stream: &mut StartStream) -> Option<Result<StartSessionEvent, Status>> {
    tokio::time::timeout(AN_EVENT_IS_DUE_WITHIN, stream.next())
        .await
        .expect("an event within the wait")
}

/// The start's task, once it has ended.
async fn the_ended_task(service: &DaemonSessionHost, task_id: &str) -> Arc<TaskHandle> {
    let task = service
        .task_registry()
        .get_by_str(task_id)
        .await
        .expect("the start's task is registered");
    let mut status = task.status_watch();
    tokio::time::timeout(AN_EVENT_IS_DUE_WITHIN, async {
        while !status.borrow().is_terminal() {
            status.changed().await.expect("status channel open");
        }
    })
    .await
    .expect("the start's task ends");
    task
}

async fn the_list(service: &DaemonSessionHost, include_starts: bool) -> ListSessionsResponse {
    service
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: VALID_TOKEN.to_string(),
            include_peers: false,
            include_starts,
        }))
        .await
        .expect("ListSessions is served")
        .into_inner()
}

/// The listed start of `task_id`, if any.
fn the_start(listed: &ListSessionsResponse, task_id: &str) -> Option<SessionStartEntry> {
    listed
        .starts
        .iter()
        .find(|start| start.task_id == task_id)
        .cloned()
}

async fn dismissing(service: &DaemonSessionHost, token: &str, task_id: &str) -> Result<(), Status> {
    service
        .dismiss_session_start(Request::direct(DismissSessionStartRequest {
            session_token: token.to_string(),
            task_id: task_id.to_string(),
        }))
        .await
        .map(|_| ())
}

async fn cancelled(service: &DaemonSessionHost, task_id: &str) {
    service
        .task_registry()
        .cancel_task(&TaskId(task_id.to_string()))
        .await;
}

fn a_missing_repository_url() -> String {
    format!(
        "file://{}/no-such-repository.git",
        std::env::temp_dir().display()
    )
}

// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_running_start_is_listed_with_its_project_agent_and_latest_line_before_its_session_exists(
) {
    // Given a start held at its worktree cut
    let held = a_daemon_holding_starts_at_the_cut();
    let service = &held.daemon.service;
    let (_stream, task_id) = a_start_naming_its_task(service).await;
    held.a_start_is_held().await;
    let task = service
        .task_registry()
        .get_by_str(&task_id)
        .await
        .expect("the start's task is registered");
    // The start's log is #start-tab 1/8's (n1): until it is green this is empty, and the listing
    // below is this node's red either way.
    let last_line = task
        .log()
        .and_then(|log| log.tail(1).lines.pop())
        .map(|line| line.text)
        .unwrap_or_default();

    // When the caller lists, asking for starts
    let listed = the_list(service, true).await;

    // Then the start is listed, running, with what its task says, and no session yet
    let labels = task.labels();
    assert_eq!(
        (
            the_start(&listed, &task_id),
            listed.sessions.len(),
            last_line.is_empty()
        ),
        (
            Some(SessionStartEntry {
                task_id: task_id.clone(),
                daemon_instance_id: the_start(&listed, &task_id)
                    .map(|start| start.daemon_instance_id)
                    .unwrap_or_default(),
                project_id: PROJECT.to_string(),
                session_type: "claude-cli".to_string(),
                agent: labels.get("agent").unwrap_or_default().to_string(),
                display_name: labels.get("display_name").unwrap_or_default().to_string(),
                state: SessionStartState::SessionStartRunning as i32,
                latest_line: last_line,
                started_unix_ms: task.created_unix_ms,
                ..SessionStartEntry::default()
            }),
            0,
            false
        )
    );
    cancelled(service, &task_id).await;
    held.releases_it().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_is_not_listed_without_include_starts() {
    // Given a start held at its worktree cut
    let held = a_daemon_holding_starts_at_the_cut();
    let service = &held.daemon.service;
    let (_stream, task_id) = a_start_naming_its_task(service).await;
    held.a_start_is_held().await;

    // When the caller lists without asking for starts, then asking for them
    let without = the_list(service, false).await;
    let with = the_list(service, true).await;

    // Then only the second listing carries the start
    assert_eq!(
        (
            without.starts.len(),
            the_start(&with, &task_id).map(|start| start.state)
        ),
        (0, Some(SessionStartState::SessionStartRunning as i32))
    );
    cancelled(service, &task_id).await;
    held.releases_it().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_succeeded_start_leaves_the_list_once_its_session_is_listed() {
    // Given a start held at its worktree cut, listed while it runs
    let held = a_daemon_holding_starts_at_the_cut();
    let service = &held.daemon.service;
    let (mut stream, task_id) = a_start_naming_its_task(service).await;
    held.a_start_is_held().await;
    let while_running = the_list(service, true).await;

    // When it goes on and creates its session
    held.releases_it().await;
    let session_id = how_it_ends(&mut stream)
        .await
        .expect("the start creates a session");
    // The stream's result can arrive before the start's task is marked succeeded, and a start still
    // running is listed beside its session: list once the task has ended.
    the_ended_task(service, &task_id).await;
    let after = the_list(service, true).await;

    // Then it was listed while it ran, and once its session is listed it is not
    assert_eq!(
        (
            the_start(&while_running, &task_id).is_some(),
            after
                .sessions
                .iter()
                .any(|session| session.session_id == session_id),
            the_start(&after, &task_id),
        ),
        (true, true, None)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_start_stays_listed_with_its_error_until_dismissed() {
    // Given a start whose clone failed
    let daemon = a_daemon_cloning_from(&a_missing_repository_url());
    let service = &daemon.service;
    let (mut stream, task_id) = a_start_naming_its_task(service).await;
    let failure = how_it_ends(&mut stream)
        .await
        .expect_err("a start from a missing repository fails");
    the_ended_task(service, &task_id).await;

    // When the caller lists, dismisses it, and lists again
    let before = the_list(service, true).await;
    let dismissed = dismissing(service, VALID_TOKEN, &task_id).await;
    let after = the_list(service, true).await;

    // Then it was listed failed with the stream's error, and is gone once dismissed
    let listed = the_start(&before, &task_id);
    assert_eq!(
        (
            listed.as_ref().map(|start| start.state),
            listed.as_ref().is_some_and(
                |start| !start.error.is_empty() && failure.message().contains(&start.error)
            ),
            dismissed.map_err(|status| status.code()),
            the_start(&after, &task_id),
        ),
        (
            Some(SessionStartState::SessionStartFailed as i32),
            true,
            Ok(()),
            None
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_start_stays_listed_as_cancelled_until_dismissed() {
    // Given a start held at its worktree cut, cancelled there
    let held = a_daemon_holding_starts_at_the_cut();
    let service = &held.daemon.service;
    let (mut stream, task_id) = a_start_naming_its_task(service).await;
    held.a_start_is_held().await;
    cancelled(service, &task_id).await;
    held.releases_it().await;
    let _ = how_it_ends(&mut stream).await;
    the_ended_task(service, &task_id).await;

    // When the caller lists, dismisses it, and lists again
    let before = the_list(service, true).await;
    let dismissed = dismissing(service, VALID_TOKEN, &task_id).await;
    let after = the_list(service, true).await;

    // Then it was listed cancelled — with no error, so a start whose undo failed names the step that
    // did, rather than only reading failed — and is gone once dismissed
    assert_eq!(
        (
            the_start(&before, &task_id).map(|start| (start.state, start.error)),
            dismissed.map_err(|status| status.code()),
            the_start(&after, &task_id),
        ),
        (
            Some((
                SessionStartState::SessionStartCancelled as i32,
                String::new()
            )),
            Ok(()),
            None
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_start_that_could_not_be_undone_is_listed_failed_naming_why() {
    // Given a start held at its worktree cut and cancelled there, on a host that removes no worktree
    let held = holding_starts_at_the_cut(a_session_host_that_removes_no_worktree);
    let service = &held.daemon.service;
    let (mut stream, task_id) = a_start_naming_its_task(service).await;
    held.a_start_is_held().await;
    cancelled(service, &task_id).await;
    held.releases_it().await;
    let _ = how_it_ends(&mut stream).await;
    the_ended_task(service, &task_id).await;

    // When the caller lists
    let list = the_list(service, true).await;

    // Then it is failed, naming the session it left and what was missing
    let listed = the_start(&list, &task_id).expect("the ended start is listed");
    assert_eq!(listed.state, SessionStartState::SessionStartFailed as i32);
    assert!(
        listed
            .error
            .starts_with("start cancelled, but its session ")
            && listed
                .error
                .contains("this daemon was given no worktree operations"),
        "{}",
        listed.error
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn dismissing_a_running_start_is_refused_until_it_is_cancelled() {
    // Given a start held at its worktree cut
    let held = a_daemon_holding_starts_at_the_cut();
    let service = &held.daemon.service;
    let (mut stream, task_id) = a_start_naming_its_task(service).await;
    held.a_start_is_held().await;

    // When the caller dismisses it while it runs, then cancels it and dismisses it again
    let while_running = dismissing(service, VALID_TOKEN, &task_id).await;
    cancelled(service, &task_id).await;
    held.releases_it().await;
    let _ = how_it_ends(&mut stream).await;
    the_ended_task(service, &task_id).await;
    let once_cancelled = dismissing(service, VALID_TOKEN, &task_id).await;

    // Then the first is refused saying to cancel it first, and the second removes it
    assert_eq!(
        (
            while_running
                .as_ref()
                .map_err(|status| (status.code(), status.message().contains("cancel it first"))),
            once_cancelled.map_err(|status| status.code()),
            the_start(&the_list(service, true).await, &task_id),
        ),
        (Err((Code::FailedPrecondition, true)), Ok(()), None)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn dismissing_another_users_start_is_refused() {
    // Given a failed start of the caller's
    let daemon = a_daemon_cloning_from(&a_missing_repository_url());
    let service = &daemon.service;
    let (mut stream, task_id) = a_start_naming_its_task(service).await;
    let _ = how_it_ends(&mut stream).await;
    the_ended_task(service, &task_id).await;

    // When another user dismisses it
    let refused = dismissing(service, ANOTHER_USERS_TOKEN, &task_id).await;

    // Then it is refused, and the start is still listed for its owner
    assert_eq!(
        (
            refused.map_err(|status| status.code()),
            the_start(&the_list(service, true).await, &task_id).is_some()
        ),
        (Err(Code::PermissionDenied), true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn dismissing_an_unknown_start_is_refused_naming_it() {
    // Given a daemon with no start
    let daemon = a_daemon_with_a_project();

    // When
    let refused = dismissing(&daemon.service, VALID_TOKEN, "no-such-task").await;

    // Then
    assert_eq!(
        refused.map_err(|status| (status.code(), status.message().contains("no-such-task"))),
        Err((Code::NotFound, true))
    );
}
