//! A session start that overruns `session_start_timeout_secs` fails `DEADLINE_EXCEEDED` naming the
//! step it was on, through each way a start reaches this daemon, and leaves nothing behind.
//!
//! The two ways in are the unary `StartSession` a client makes and the operator start a satellite
//! makes (`HostSessionStarter`). Both reach the one generic start, so both run under the deadline.
//!
//! A clone that never finishes uses the host's
//! [`ProjectCloner`](tddy_agent_launch::project_cloner::ProjectCloner) port, waiting until the
//! deadline cancels it. The undo uses the host's
//! [`WorktreeCut`](tddy_session_split::worktree_cut::WorktreeCut) port held while the deadline
//! passes on an injected [`StartClock`](tddy_agent_launch::start_deadline::StartClock), then
//! released inside its grace — no git hooks and no real-time waits.
//!
//! These live in this crate rather than in `tddy-agent-launch` because the host that builds the
//! `LaunchSessions` a start runs on is `DaemonSessionHost`, and this crate owns it.
//!
//! Feature docs: docs/ft/daemon/session-agent-roster.md (A start has a deadline)

#![cfg(unix)]

#[path = "real_worktrees/mod.rs"]
mod real_worktrees;

use real_worktrees::with_real_worktrees;
use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tddy_agent_launch::start_deadline::StartClock;
use tokio::time::Instant;

use tddy_daemon_extensions::{
    OperatorBranchChoice, OperatorSessionStart, OperatorStartOutcome, SessionStarter,
};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::{Code, Request, Status};
use tddy_service::proto::session::{SessionService as SessionServiceTrait, StartSessionRequest};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::operator_session_starter::HostSessionStarter;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "session-start-deadline-token";
const PROJECT: &str = "session-start-deadline-project";
const CUT_BRANCH: &str = "session-start-deadline-cut";

/// Past this the start is not bounded at all. The deadline under test is one second.
const A_START_THAT_HANGS: Duration = Duration::from_secs(60);

fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// The daemon config: the current user mapped, and a one-second session start deadline.
fn a_config_with_a_one_second_start_deadline() -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().expect("a config directory");
    let user = current_os_user();
    let yaml = "session_start_timeout_secs: 1\n";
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
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    )
}

/// A daemon with one registered project, and the repository the project is served from.
struct ADaemon {
    service: Arc<DaemonSessionHost>,
    /// Where the project's worktrees are cut: the clone's destination, or the existing repository.
    repo: PathBuf,
    sessions: tempfile::TempDir,
    _config: tempfile::TempDir,
    _repository: Option<tempfile::TempDir>,
}

fn write_projects(sessions: &tempfile::TempDir, git_url: &str, main_repo_path: &Path) {
    let projects = sessions.path().join("projects");
    std::fs::create_dir_all(&projects).expect("a projects directory");
    std::fs::write(
        projects.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT}\n    name: session-start-deadline\n    git_url: \"{git_url}\"\n    main_repo_path: {}\n",
            main_repo_path.display()
        ),
    )
    .expect("write the projects");
}

struct NeverFinishingProjectCloner;

impl tddy_agent_launch::project_cloner::ProjectCloner for NeverFinishingProjectCloner {
    fn clone_repo(
        &self,
        _git_url: &str,
        _dest: &Path,
        _env: &BTreeMap<String, String>,
        cancel: &tokio_util::sync::CancellationToken,
        _on_progress: &mut dyn FnMut(tddy_spawn::git_progress::GitProgress),
    ) -> Result<(), String> {
        tokio::runtime::Handle::current().block_on(cancel.cancelled());
        Err("clone cancelled".to_string())
    }
}

/// A project whose clone never finishes until the deadline cancels it.
fn a_daemon_whose_clone_never_finishes() -> ADaemon {
    let sessions = tempfile::tempdir().expect("a sessions directory");
    let repo = sessions.path().join("repos").join(PROJECT);
    write_projects(&sessions, "https://192.0.2.1/nobody/nothing.git", &repo);
    let (config_dir, config) = a_config_with_a_one_second_start_deadline();
    ADaemon {
        service: Arc::new(
            a_session_host(config, sessions.path().to_path_buf())
                .with_project_cloner(Arc::new(NeverFinishingProjectCloner)),
        ),
        repo,
        sessions,
        _config: config_dir,
        _repository: None,
    }
}

/// A start clock this suite moves itself: a deadline passes when the test advances it past, never
/// after a real-time wait. It also says when a start has begun waiting on it for an instant still
/// ahead — the grace a start is given once its deadline has expired.
struct ManualStartClock {
    now: tokio::sync::watch::Sender<Instant>,
    sleeps: tokio::sync::watch::Sender<Vec<Instant>>,
}

impl ManualStartClock {
    fn new() -> Arc<ManualStartClock> {
        Arc::new(ManualStartClock {
            now: tokio::sync::watch::channel(Instant::now()).0,
            sleeps: tokio::sync::watch::channel(Vec::new()).0,
        })
    }

    fn advance(&self, by: Duration) {
        self.now.send_modify(|now| *now += by);
    }

    /// Waits until a start sleeps on this clock until an instant after now — after the deadline
    /// has expired, that is the start being given its grace.
    async fn a_start_waits_past_now(&self) {
        let now = StartClock::now(self);
        let mut sleeps = self.sleeps.subscribe();
        sleeps
            .wait_for(|sleeps| sleeps.iter().any(|until| *until > now))
            .await
            .expect("the clock outlives the wait");
    }
}

impl StartClock for ManualStartClock {
    fn now(&self) -> Instant {
        *self.now.borrow()
    }

    fn sleep_until(&self, until: Instant) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.sleeps.send_modify(|sleeps| sleeps.push(until));
        let mut now = self.now.subscribe();
        Box::pin(async move {
            let _ = now.wait_for(|now| *now >= until).await;
        })
    }
}

struct HeldWorktreeCut {
    began_tx: tokio::sync::watch::Sender<bool>,
    release_tx: tokio::sync::watch::Sender<bool>,
}

impl HeldWorktreeCut {
    fn new() -> Arc<Self> {
        let (began_tx, _) = tokio::sync::watch::channel(false);
        let (release_tx, _) = tokio::sync::watch::channel(false);
        Arc::new(Self {
            began_tx,
            release_tx,
        })
    }

    async fn began(&self) {
        let mut rx = self.began_tx.subscribe();
        let _ = rx.wait_for(|began| *began).await;
    }

    fn release(&self) {
        self.release_tx.send_replace(true);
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

struct ADaemonWithAHeldCut {
    daemon: ADaemon,
    held: Arc<HeldWorktreeCut>,
    clock: Arc<ManualStartClock>,
}

impl Drop for ADaemonWithAHeldCut {
    fn drop(&mut self) {
        self.held.release();
    }
}

/// A project whose worktree cut is held while the deadline passes on a manual clock, then released
/// inside its grace.
fn a_daemon_whose_worktree_cut_outlasts_the_deadline() -> ADaemonWithAHeldCut {
    let repository = tempfile::tempdir().expect("a repository directory");
    a_repository_whose_origin_is_itself(repository.path());
    let held = HeldWorktreeCut::new();
    let clock = ManualStartClock::new();
    let sessions = tempfile::tempdir().expect("a sessions directory");
    write_projects(&sessions, "", repository.path());
    let (config_dir, config) = a_config_with_a_one_second_start_deadline();
    let host = a_session_host(config, sessions.path().to_path_buf())
        .with_worktree_cut(Arc::clone(&held) as _)
        .with_start_clock(Arc::clone(&clock) as Arc<dyn StartClock>);
    ADaemonWithAHeldCut {
        daemon: ADaemon {
            service: Arc::new(host),
            repo: repository.path().to_path_buf(),
            sessions,
            _config: config_dir,
            _repository: Some(repository),
        },
        held,
        clock,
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

fn branch_exists(repo: &Path, branch: &str) -> bool {
    tddy_workspace_bins::git_stub::command()
        .current_dir(repo)
        .args([
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .status()
        .expect("git runs")
        .success()
}

fn entries_under(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| {
                    e.expect("a directory entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        })
        .unwrap_or_default()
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

/// The operator start a satellite makes: keyed by the OS user, with no session token.
fn an_operator_claude_cli_start() -> OperatorSessionStart {
    OperatorSessionStart {
        os_user: current_os_user(),
        project_id: PROJECT.to_string(),
        session_type: "claude-cli".to_string(),
        model: "claude-opus-4-8".to_string(),
        initial_prompt: String::new(),
        branch: OperatorBranchChoice::NewBranchFromBase {
            new_branch_name: CUT_BRANCH.to_string(),
            integration_base_ref: String::new(),
        },
    }
}

/// An operator's workspace session on a branch it cuts, which answers once its worktree is cut.
fn an_operator_workspace_start() -> OperatorSessionStart {
    OperatorSessionStart {
        session_type: "workspace".to_string(),
        model: String::new(),
        ..an_operator_claude_cli_start()
    }
}

/// The message of a start that failed `DEADLINE_EXCEEDED`.
fn a_deadline_exceeded(result: Result<impl std::fmt::Debug, Status>) -> String {
    let status = result.expect_err("a start past its deadline does not succeed");
    assert_eq!(status.code, Code::DeadlineExceeded, "{status:?}");
    status.message
}

// -- acceptance ---------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_unary_start_whose_clone_never_finishes_fails_deadline_exceeded_naming_the_clone() {
    // Given — a project whose clone never finishes, under a one-second session start deadline
    let daemon = a_daemon_whose_clone_never_finishes();

    // When — the unary StartSession is asked for a claude-cli session on it
    let answered: Result<_, Status> = tokio::time::timeout(
        A_START_THAT_HANGS,
        SessionServiceTrait::start_session(&*daemon.service, Request::direct(a_claude_cli_start())),
    )
    .await
    .expect("the start ended with no deadline of its own");

    // Then — DEADLINE_EXCEEDED naming the clone, and no session directory is left behind
    let message = a_deadline_exceeded(answered.map(|response| response.into_inner()));
    assert!(message.contains("clone"), "{message}");
    assert!(
        entries_under(&daemon.sessions.path().join("sessions")).is_empty(),
        "no session directory left behind"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operator_start_whose_clone_never_finishes_fails_deadline_exceeded_naming_the_clone() {
    // Given — a project whose clone never finishes, started by an operator
    let daemon = a_daemon_whose_clone_never_finishes();
    let starter = HostSessionStarter::new(Arc::clone(&daemon.service));

    // When — the operator's start is asked for
    let answered: Result<OperatorStartOutcome, Status> = tokio::time::timeout(
        A_START_THAT_HANGS,
        starter.start_for_operator(an_operator_claude_cli_start()),
    )
    .await
    .expect("the operator start ended with no deadline of its own");

    // Then — DEADLINE_EXCEEDED naming the clone, and no session directory is left behind
    let message = a_deadline_exceeded(answered);
    assert!(message.contains("clone"), "{message}");
    assert!(
        entries_under(&daemon.sessions.path().join("sessions")).is_empty(),
        "no session directory left behind"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operator_start_that_answers_inside_its_grace_is_undone_by_its_operator_key() {
    // Given — a project whose worktree cut is held, an operator workspace start on it that has
    // reached the cut, and its one-second deadline then passed on the manual clock
    let held = a_daemon_whose_worktree_cut_outlasts_the_deadline();
    let starter = HostSessionStarter::new(Arc::clone(&held.daemon.service));
    let start = tokio::spawn(async move {
        starter
            .start_for_operator(an_operator_workspace_start())
            .await
    });
    tokio::time::timeout(A_START_THAT_HANGS, held.held.began())
        .await
        .expect("the start reached its worktree cut");
    held.clock.advance(Duration::from_secs(2));
    held.clock.a_start_waits_past_now().await;

    // When — the cut answers with the session, inside the start's grace
    held.held.release();
    let answered: Result<OperatorStartOutcome, Status> =
        tokio::time::timeout(A_START_THAT_HANGS, start)
            .await
            .expect("the operator start ended with no deadline of its own")
            .expect("the start task did not panic");

    // Then — DEADLINE_EXCEEDED naming the worktree, and the session and the branch it cut are gone
    let daemon = &held.daemon;
    let message = a_deadline_exceeded(answered);
    assert!(message.contains("worktree"), "{message}");
    assert!(
        entries_under(&daemon.sessions.path().join("sessions")).is_empty(),
        "no session directory left behind"
    );
    assert_eq!(
        worktrees_of(&daemon.repo).len(),
        1,
        "the session's worktree was removed"
    );
    assert!(
        !branch_exists(&daemon.repo, CUT_BRANCH),
        "the branch the start cut was removed"
    );
}
