//! Acceptance: a streamed session start keeps its progress as its task's tagged log. The task is kept
//! (it outlives the default retention) and labelled with who started what, its log tells every step
//! the stream told — in the stream's order — and it ends with a line saying how the start ended; a
//! start that created a session names it in the task's result.
//!
//! The daemon runs in-process (`DaemonSessionHost`, claude-cli with `/bin/cat` as its binary). A
//! failing clone needs no fake: the project's URL is a `file://` path that does not exist. A slow
//! clone is an SSH remote at an address nothing answers on (TEST-NET-1, RFC 5737).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-task-log.md

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use pretty_assertions::assert_eq;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_rpc::{Request, Status};
use tddy_service_interface::proto::session::start_phase::{Boundary, Step};
use tddy_service_interface::proto::session::start_session_event::Event as StartEvent;
use tddy_service_interface::proto::session::{
    SessionService as SessionServiceTrait, StartSessionEvent, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::service_util::set_agent_sockets;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_task_api::api::{Retention, TaskHandle, TaskStatus};
use tddy_task_handle::task_log::LogLine;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "start-log-token";
const PROJECT: &str = "start-log-project";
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

/// A settler for which no remote is reached over SSH, so a start's clone is what waits.
struct NoKeyToSettle;

#[async_trait::async_trait]
impl tddy_ssh_key_api::api::KeySettler for NoKeyToSettle {
    async fn settle_key(
        &self,
        _shell: &dyn tddy_remote_shell_api::api::RemoteShell,
        _destination: &tddy_ssh_key_api::api::SshDestination,
        _prompting: tddy_ssh_key_api::api::KeyPrompting<'_>,
        _loading: &tddy_ssh_key_api::api::KeyLoading,
    ) -> Result<tddy_ssh_key_api::api::GitKey, tddy_ssh_key_api::api::KeyRefusal> {
        Ok(tddy_ssh_key_api::api::GitKey::NotOverSsh)
    }
}

fn a_session_host(config: DaemonConfig, sessions_base: PathBuf) -> DaemonSessionHost {
    a_host_given_no_settler(config, sessions_base).with_key_settler(Arc::new(NoKeyToSettle))
}

fn a_host_given_no_settler(config: DaemonConfig, sessions_base: PathBuf) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == VALID_TOKEN).then(|| user.clone()));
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

/// An OS user with no ssh-agent: the lookup a daemon installs, which a clone over SSH asks.
struct NoSshAgent;

impl AgentSocketResolver for NoSshAgent {
    fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
        Ok(None)
    }
}

/// A daemon whose project must first be cloned from `git_url`.
fn a_daemon_cloning_from(git_url: &str) -> ADaemon {
    set_agent_sockets(Arc::new(NoSshAgent));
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
    let sessions = tempfile::tempdir().expect("a sessions directory");
    let projects = sessions.path().join("projects");
    std::fs::create_dir_all(&projects).expect("the projects directory");
    std::fs::write(
        projects.join("projects.yaml"),
        format!("projects:\n  - project_id: {PROJECT}\n    name: start-log\n{project_fields}"),
    )
    .expect("register the project");
    let (config_dir, config) = a_config_for_the_current_user();
    ADaemon {
        service: a_session_host(config, sessions.path().to_path_buf()),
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

fn git(cwd: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .status()
        .unwrap_or_else(|err| panic!("git {args:?} in {cwd:?}: {err}"));
    assert!(status.success(), "git {args:?} failed in {cwd:?}");
}

// ---------------------------------------------------------------------------------------------
// Starts

fn a_claude_cli_start() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        project_id: PROJECT.to_string(),
        session_type: "claude-cli".to_string(),
        model: "claude-opus-4-8".to_string(),
        ..Default::default()
    }
}

fn a_start_on_branch(branch: &str, on_branch_conflict: &str) -> StartSessionRequest {
    StartSessionRequest {
        branch_worktree_intent: "new_branch_from_base".to_string(),
        new_branch_name: branch.to_string(),
        on_branch_conflict: on_branch_conflict.to_string(),
        ..a_claude_cli_start()
    }
}

/// How a start's stream went: its task, the steps it told in order, and how it ended.
struct WhatTheStreamSaid {
    task_id: String,
    steps: Vec<(String, String)>,
    session_id: Option<String>,
    failure: Option<Status>,
}

async fn a_start_run_to_its_end(
    service: &DaemonSessionHost,
    request: StartSessionRequest,
) -> WhatTheStreamSaid {
    let mut stream = service
        .stream_start_session(Request::direct(request))
        .await
        .expect("the start is accepted")
        .into_inner();
    let mut said = WhatTheStreamSaid {
        task_id: String::new(),
        steps: Vec::new(),
        session_id: None,
        failure: None,
    };
    while let Some(item) = next_event(&mut stream).await {
        match item {
            Ok(StartSessionEvent { event: Some(event) }) => match event {
                StartEvent::Started(started) => said.task_id = started.task_id,
                StartEvent::Phase(phase) => said.steps.push((
                    step_name(Step::try_from(phase.step).expect("a known step")),
                    boundary_name(Boundary::try_from(phase.boundary).expect("a known boundary")),
                )),
                StartEvent::Result(result) => {
                    said.session_id = Some(result.session_id).filter(|id| !id.is_empty())
                }
                _ => {}
            },
            Ok(StartSessionEvent { event: None }) => panic!("an event without a variant"),
            Err(status) => said.failure = Some(status),
        }
    }
    assert!(!said.task_id.is_empty(), "the start named its task");
    said
}

async fn next_event(
    stream: &mut (impl Stream<Item = Result<StartSessionEvent, Status>> + Unpin),
) -> Option<Result<StartSessionEvent, Status>> {
    tokio::time::timeout(AN_EVENT_IS_DUE_WITHIN, stream.next())
        .await
        .expect("an event within the wait")
}

fn step_name(step: Step) -> String {
    match step {
        Step::Clone => "clone",
        Step::Worktree => "worktree",
        Step::SemanticIndex => "semantic_index",
        Step::Agent => "agent",
        Step::KeyUnlock => "key_unlock",
        Step::VaultUnlock => "vault_unlock",
        Step::Reattach => "reattach",
        Step::SessionFiles => "session_files",
        Step::Unspecified => panic!("a phase without a step"),
    }
    .to_string()
}

fn boundary_name(boundary: Boundary) -> String {
    match boundary {
        Boundary::Begin => "begin",
        Boundary::End => "end",
        Boundary::Unspecified => panic!("a phase without a boundary"),
    }
    .to_string()
}

// ---------------------------------------------------------------------------------------------
// The start's task

/// The task a start ran as, once it has ended.
async fn the_ended_start_task(service: &DaemonSessionHost, task_id: &str) -> Arc<TaskHandle> {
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

fn its_log(task: &TaskHandle) -> Vec<LogLine> {
    task.log()
        .expect("the start's task has a log")
        .read(0, 10_000)
        .lines
}

fn tagged(lines: &[LogLine], kind: &str) -> Vec<BTreeMap<String, String>> {
    lines
        .iter()
        .filter_map(|line| line.tag.as_ref())
        .filter(|tag| tag.kind == kind)
        .map(|tag| tag.attributes.clone())
        .collect()
}

/// The steps the log told, as (step, boundary), in order.
fn the_steps_it_logged(lines: &[LogLine]) -> Vec<(String, String)> {
    tagged(lines, "start.step")
        .into_iter()
        .map(|attributes| (attributes["step"].clone(), attributes["boundary"].clone()))
        .collect()
}

/// The last line's tag kind and attributes.
fn the_last_line(lines: &[LogLine]) -> (String, BTreeMap<String, String>) {
    let last = lines.last().expect("the log is not empty");
    let tag = last.tag.clone().expect("the last line is tagged");
    (tag.kind, tag.attributes)
}

fn attributes(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_streamed_start_is_a_kept_task_with_a_line_log_and_its_owner_labels() {
    // Given
    let daemon = a_daemon_with_a_project();
    let request = StartSessionRequest {
        display_name: "fix the drawer".to_string(),
        orchestrator_session_id: "01J0ORCHESTRATOR".to_string(),
        ..a_claude_cli_start()
    };

    // When
    let said = a_start_run_to_its_end(&daemon.service, request).await;
    let task = the_ended_start_task(&daemon.service, &said.task_id).await;

    // Then
    assert_eq!(
        (
            task.retention(),
            task.log().is_some(),
            task.labels().0.clone()
        ),
        (
            Retention::Kept,
            true,
            attributes(&[
                ("os_user", current_os_user().as_str()),
                ("project_id", PROJECT),
                ("session_type", "claude-cli"),
                ("display_name", "fix the drawer"),
                ("orchestrator_session_id", "01J0ORCHESTRATOR"),
            ])
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_log_tells_each_step_beginning_and_ending_in_the_order_the_stream_sent_them() {
    // Given
    let daemon = a_daemon_with_a_project();

    // When
    let said = a_start_run_to_its_end(&daemon.service, a_claude_cli_start()).await;
    let task = the_ended_start_task(&daemon.service, &said.task_id).await;

    // Then
    assert_eq!(
        said.failure.map(|status| status.message),
        None,
        "the start succeeds"
    );
    assert_eq!(the_steps_it_logged(&its_log(&task)), said.steps);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_log_ends_with_the_session_it_created_and_the_task_result_names_it() {
    // Given
    let daemon = a_daemon_with_a_project();

    // When
    let said = a_start_run_to_its_end(&daemon.service, a_claude_cli_start()).await;
    let task = the_ended_start_task(&daemon.service, &said.task_id).await;

    // Then
    let session_id = said.session_id.expect("the start created a session");
    assert_eq!(
        (
            the_last_line(&its_log(&task)),
            task.result_json.lock().unwrap().clone()
        ),
        (
            (
                "start.end".to_string(),
                attributes(&[("state", "succeeded"), ("session_id", session_id.as_str())])
            ),
            Some(serde_json::json!({ "session_id": session_id }).to_string())
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_whose_clone_fails_ends_its_log_with_the_error() {
    // Given — a project whose repository does not exist
    let daemon = a_daemon_cloning_from("file:///nonexistent/start-log/nothing.git");

    // When
    let said = a_start_run_to_its_end(&daemon.service, a_claude_cli_start()).await;
    let task = the_ended_start_task(&daemon.service, &said.task_id).await;

    // Then
    let failure = said.failure.expect("the start fails");
    let (kind, ended) = the_last_line(&its_log(&task));
    assert_eq!(
        (
            kind,
            ended.get("state").cloned(),
            ended.get("error").cloned()
        ),
        (
            "start.end".to_string(),
            Some("failed".to_string()),
            Some(failure.message)
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_on_a_host_given_no_key_settler_is_refused_by_name() {
    // Given — a project cloned over SSH, on a host given nothing that settles SSH keys
    let mut daemon = a_daemon_cloning_from("ssh://git@192.0.2.1/nobody/nothing.git");
    let (config_dir, config) = a_config_for_the_current_user();
    daemon.service = a_host_given_no_settler(config, daemon._sessions.path().to_path_buf());
    daemon._config = config_dir;

    // When
    let said = a_start_run_to_its_end(&daemon.service, a_claude_cli_start()).await;

    // Then
    let failure = said.failure.expect("the start fails");
    assert_eq!(failure.code(), tddy_rpc::Code::Unavailable);
    assert!(
        failure
            .message
            .contains("this host was given nothing that settles SSH keys"),
        "{}",
        failure.message
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_start_ends_its_log_cancelled() {
    // Given — a start whose clone waits on an address nothing answers
    let daemon = a_daemon_cloning_from("ssh://git@192.0.2.1/nobody/nothing.git");
    let mut stream = daemon
        .service
        .stream_start_session(Request::direct(a_claude_cli_start()))
        .await
        .expect("the start is accepted")
        .into_inner();
    let task_id = match next_event(&mut stream)
        .await
        .expect("a first event")
        .expect("not an error")
        .event
    {
        Some(StartEvent::Started(started)) => started.task_id,
        other => panic!("the first event names the task: {other:?}"),
    };

    // When
    assert!(
        daemon
            .service
            .task_registry()
            .cancel_task(&tddy_task_api::api::TaskId(task_id.clone()))
            .await,
        "the start's task is cancellable"
    );
    while next_event(&mut stream).await.is_some() {}
    let task = the_ended_start_task(&daemon.service, &task_id).await;

    // Then
    let (kind, ended) = the_last_line(&its_log(&task));
    assert_eq!(
        (kind, ended.get("state").cloned()),
        ("start.end".to_string(), Some("cancelled".to_string()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_refused_for_a_taken_branch_ends_failed_naming_the_branch_and_its_owner() {
    // Given — a session that owns `feature/taken`
    let daemon = a_daemon_with_a_project();
    let owner = a_start_run_to_its_end(&daemon.service, a_start_on_branch("feature/taken", ""))
        .await
        .session_id
        .expect("the first start created a session");

    // When — a second start asks for the same branch and to be refused on a conflict
    let said = a_start_run_to_its_end(
        &daemon.service,
        a_start_on_branch("feature/taken", "reject"),
    )
    .await;
    let task = the_ended_start_task(&daemon.service, &said.task_id).await;

    // Then — the stream still answered the conflict, and the task's log and status call it failed
    let (kind, ended) = the_last_line(&its_log(&task));
    assert_eq!(
        (
            kind,
            ended.get("state").cloned(),
            ended.get("branch").cloned(),
            ended.get("owner_session_id").cloned(),
            matches!(task.status(), TaskStatus::Failed { .. }),
        ),
        (
            "start.end".to_string(),
            Some("failed".to_string()),
            Some("feature/taken".to_string()),
            Some(owner),
            true,
        )
    );
}
