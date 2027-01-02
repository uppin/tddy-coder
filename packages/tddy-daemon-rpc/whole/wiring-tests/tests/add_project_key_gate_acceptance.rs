//! The add-project clone settles its SSH key first, asking the caller with the at-start wait, and
//! clones in batch mode (`#key-unlock` 5/7).
//!
//! The daemon is real down to the clone; the key gate is a recording stand-in that answers as told
//! (the loader behind it is `settling_git_key_gate_acceptance.rs`'s).
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-daemon-git-key-prd.md

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_host_service::multi_host::{EligibleDaemonSource, LocalOnlyEligibleDaemonSource};
use tddy_rpc::Request;
use tddy_service::proto::project::{
    AddProjectToHostRequest, ProjectService as ProjectServiceTrait,
};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_ssh_key_api::api::{KeyOperation, PromptWait, SshDestination};
use tddy_worktree_service::api::git_key_gate::{GitKeyGate, KeyAsking};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const GIVEN_PROJECT_ID: &str = "11111111-2222-4333-8444-555555555666";
const AN_SSH_REMOTE: &str = "ssh://git@git.example.com/acme/alpha.git";
const THE_REFUSAL: &str =
    "the key /home/ada/.ssh/id_ed25519 has a passphrase and nobody unlocked it: ssh-add /home/ada/.ssh/id_ed25519";

/// What the gate was asked, and what it answers.
struct ARecordingGate {
    answer: Result<(), String>,
    asked: Mutex<Vec<(SshDestination, KeyAsking)>>,
}

impl ARecordingGate {
    fn answering(answer: Result<(), String>) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
        })
    }

    fn asked(&self) -> Vec<(SshDestination, KeyAsking)> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl GitKeyGate for ARecordingGate {
    async fn settle(
        &self,
        _os_user: &str,
        destination: &SshDestination,
        asking: KeyAsking,
    ) -> Result<(), String> {
        self.asked
            .lock()
            .unwrap()
            .push((destination.clone(), asking));
        self.answer.clone()
    }
}

fn require_git() {
    let ok = tddy_workspace_bins::git_stub::command()
        .arg("--version")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    assert!(
        ok,
        "git must be available for add_project_to_host acceptance tests"
    );
}

fn run_git(cwd: &Path, args: &[&str]) {
    let st = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .status()
        .unwrap_or_else(|e| panic!("git {:?} in {:?}: {e}", args, cwd));
    assert!(st.success(), "git {:?} failed in {:?}", args, cwd);
}

/// A source repository the daemon can clone from, given as a local `git_url`.
fn a_source_repo(dir: &Path) -> String {
    require_git();
    std::fs::create_dir_all(dir).unwrap();
    run_git(dir, &["init"]);
    run_git(dir, &["config", "user.email", "t@e.st"]);
    run_git(dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join("README.md"), "x\n").unwrap();
    run_git(dir, &["add", "README.md"]);
    run_git(dir, &["commit", "-m", "init"]);
    dir.to_str().unwrap().to_string()
}

/// Config that clones into `repos_base` (absolute, so it overrides the OS user's home) for the
/// current `$USER`, keeping the test hermetic.
fn test_config(os_user: &str, repos_base: &Path) -> DaemonConfig {
    let yaml = format!(
        r#"
repos_base_path: "{repos}"
"#,
        repos = repos_base.display(),
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    // Keep the config tempdir alive for the process lifetime — leak is fine in a test binary.
    std::mem::forget(dir);
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"testuser\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn test_service_with_gate(
    config: DaemonConfig,
    tddy_data_dir: PathBuf,
    gate: Arc<dyn GitKeyGate>,
) -> TestDaemon {
    let sessions_base = tddy_data_dir.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver =
        Arc::new(|token| (token == TEST_TOKEN).then(|| "testuser".to_string()));
    let eligible: Arc<dyn EligibleDaemonSource> =
        Arc::new(LocalOnlyEligibleDaemonSource::for_config(&config));
    TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            tddy_data_dir,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_daemon_livekit::peer_routing::peer_routing_over(
                &config,
                Some(LiveKitDiscoveryHandles {
                    eligible_daemon_source: eligible,
                    common_room_livekit_room: Arc::new(tokio::sync::RwLock::new(None)),
                }),
            ),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(
                tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                    tddy_fs_testing::disk_fs(),
                ),
            ),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_git_key_gate(gate),
    )
}

fn a_request(project_id: &str, git_url: &str) -> AddProjectToHostRequest {
    AddProjectToHostRequest {
        session_token: TEST_TOKEN.to_string(),
        project_id: project_id.to_string(),
        name: "alpha".to_string(),
        git_url: git_url.to_string(),
        main_branch_ref: String::new(),
        // Empty target = local daemon (routes to the local clone/persist branch).
        daemon_instance_id: String::new(),
        user_relative_path: String::new(),
    }
}

fn a_host_with(gate: Arc<dyn GitKeyGate>) -> (TestDaemon, tempfile::TempDir, tempfile::TempDir) {
    let os_user = std::env::var("USER").expect("USER is set");
    let data_dir = tempfile::tempdir().unwrap();
    let repos_base = tempfile::tempdir().unwrap();
    let service = test_service_with_gate(
        test_config(&os_user, repos_base.path()),
        data_dir.path().to_path_buf(),
        gate,
    );
    (service, data_dir, repos_base)
}

#[tokio::test]
async fn add_project_to_host_asks_the_caller_with_the_start_wait_before_it_clones() {
    // Given a gate that stops the clone once it has been asked
    let gate = ARecordingGate::answering(Err(THE_REFUSAL.to_string()));
    let (service, _data, _repos) = a_host_with(gate.clone());

    // When the operator adds a project reached over SSH to this host
    let _ = service
        .add_project_to_host(Request::direct(a_request(GIVEN_PROJECT_ID, AN_SSH_REMOTE)))
        .await;

    // Then the caller was asked about the add-project, with the two-minute wait, for its host
    assert_eq!(
        gate.asked(),
        vec![(
            SshDestination::to("git.example.com"),
            KeyAsking::Caller {
                operator: "testuser".to_string(),
                session_id: None,
                operation: KeyOperation::AddProject,
                wait: PromptWait::AtStart,
            },
        )]
    );
}

#[tokio::test]
async fn a_refused_key_fails_the_add_project_with_the_gates_reason_and_clones_nothing() {
    // Given a key nobody unlocked
    let gate = ARecordingGate::answering(Err(THE_REFUSAL.to_string()));
    let (service, _data, repos) = a_host_with(gate);

    // When the operator adds the project
    let refused = service
        .add_project_to_host(Request::direct(a_request(GIVEN_PROJECT_ID, AN_SSH_REMOTE)))
        .await
        .expect_err("the key could not be made usable");

    // Then the refusal is the gate's, and no clone was started
    assert!(
        refused.message().contains(THE_REFUSAL),
        "{}",
        refused.message()
    );
    assert_eq!(
        std::fs::read_dir(repos.path()).unwrap().count(),
        0,
        "nothing was cloned"
    );
}

#[tokio::test]
async fn a_local_remote_is_cloned_without_asking() {
    // Given a project whose remote is a local path
    let gate = ARecordingGate::answering(Err("must not be asked".to_string()));
    let (service, _data, _repos) = a_host_with(gate.clone());
    let source_dir = tempfile::tempdir().unwrap();
    let source = a_source_repo(&source_dir.path().join("source"));

    // When the operator adds it
    service
        .add_project_to_host(Request::direct(a_request(GIVEN_PROJECT_ID, &source)))
        .await
        .expect("a local remote needs no key");

    // Then nobody was asked
    assert_eq!(gate.asked(), Vec::new());
}
