//! `PullWorktree` and `PushWorktree` settle the remote's SSH key, asking the caller, before git
//! runs (`#key-unlock` 5/7).
//!
//! Real repositories: a bare `origin` the session's worktree tracks, reached under an SSH URL that
//! a local `insteadOf` rewrites to the bare path — so git really pushes and fetches, while the key
//! gate sees the SSH destination the operator configured. The gate is a recording stand-in: the
//! loader behind it is tested in `tddy-ssh-key` and `tddy-agent-launch`.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-daemon-git-key-prd.md

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service::proto::worktree::{SessionWorktreeRequest, WorktreeService};
use tddy_ssh_key::{KeyOperation, PromptWait, SshDestination};
use tddy_worktree_service::git_key_gate::{GitKeyGate, KeyAsking};
use tddy_worktree_service::test_util::TEST_TOKEN;
use tddy_worktree_service::WorktreeServiceImpl;

const SESSION: &str = "01900000-0000-7000-8000-AABB00000601";
const THE_REMOTE: &str = "ssh://git@git.example.com/acme/alpha.git";
const THE_REFUSAL: &str =
    "the key /home/ada/.ssh/id_ed25519 has a passphrase and nobody unlocked it: ssh-add /home/ada/.ssh/id_ed25519";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "dev")
        .env("GIT_AUTHOR_EMAIL", "dev@example.com")
        .env("GIT_COMMITTER_NAME", "dev")
        .env("GIT_COMMITTER_EMAIL", "dev@example.com")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// What the gate was asked, and what it answers.
struct ARecordingGate {
    answer: Result<(), String>,
    asked: Mutex<Vec<(String, SshDestination, KeyAsking)>>,
}

impl ARecordingGate {
    fn answering(answer: Result<(), String>) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
        })
    }

    fn asked(&self) -> Vec<(String, SshDestination, KeyAsking)> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl GitKeyGate for ARecordingGate {
    async fn settle(
        &self,
        os_user: &str,
        destination: &SshDestination,
        asking: KeyAsking,
    ) -> Result<(), String> {
        self.asked
            .lock()
            .unwrap()
            .push((os_user.to_string(), destination.clone(), asking));
        self.answer.clone()
    }
}

/// A session whose worktree tracks `origin`, published under [`THE_REMOTE`], with one local
/// commit not yet pushed, served by a worktree service whose key gate is `gate`.
struct ASession {
    _root: tempfile::TempDir,
    bare: PathBuf,
    worktree: PathBuf,
    service: WorktreeServiceImpl,
    os_user: String,
}

fn a_session_with(gate: Arc<dyn GitKeyGate>, remote_url: Option<&str>) -> ASession {
    let root = tempfile::tempdir().unwrap();
    let bare = root.path().join("origin.git");
    let worktree = root.path().join("worktree");
    git(
        root.path(),
        &["init", "--bare", "-b", "main", bare.to_str().unwrap()],
    );
    git(
        root.path(),
        &["clone", bare.to_str().unwrap(), worktree.to_str().unwrap()],
    );
    git(&worktree, &["commit", "--allow-empty", "-m", "first"]);
    git(&worktree, &["push", "-u", "origin", "HEAD:main"]);
    if let Some(url) = remote_url {
        git(&worktree, &["remote", "set-url", "origin", url]);
        git(
            &worktree,
            &["config", &format!("url.{}.insteadOf", bare.display()), url],
        );
    }
    git(&worktree, &["commit", "--allow-empty", "-m", "second"]);

    let os_user = std::env::var("USER").expect("USER is set");
    let data_dir = root.path().join("data");
    a_session_record(&data_dir, &worktree);
    let service = WorktreeServiceImpl::new(
        a_config_for(&os_user, root.path()),
        data_dir,
        Arc::new(|token: &str| (token == TEST_TOKEN).then(|| "testuser".to_string())),
    )
    .with_git_key_gate(gate);
    ASession {
        _root: root,
        bare,
        worktree,
        service,
        os_user,
    }
}

fn a_config_for(os_user: &str, dir: &Path) -> DaemonConfig {
    let path = dir.join("config.yaml");
    std::fs::write(&path, "").unwrap();
    std::fs::write(
        dir.join("users.yaml"),
        format!("- github_user: \"testuser\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    DaemonConfig::load(&path).unwrap()
}

fn a_session_record(data_dir: &Path, worktree: &Path) {
    let session_dir = data_dir.join("sessions").join(SESSION);
    std::fs::create_dir_all(&session_dir).unwrap();
    let meta = tddy_core::session_metadata::SessionMetadata {
        owner_subject: None,
        display_name: Some("fix-login".to_string()),
        effort: None,
        session_id: SESSION.to_string(),
        project_id: "project-a".to_string(),
        created_at: "2026-12-09T10:00:00Z".to_string(),
        updated_at: "2026-12-09T10:00:00Z".to_string(),
        status: "active".to_string(),
        repo_path: Some(worktree.display().to_string()),
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: None,
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: Some("Running".to_string()),
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    };
    tddy_core::session_metadata::write_session_metadata(&session_dir, &meta)
        .expect("the session's .session.yaml");
}

fn a_request() -> Request<SessionWorktreeRequest> {
    Request::direct(SessionWorktreeRequest {
        session_token: TEST_TOKEN.to_string(),
        project_id: "project-a".to_string(),
        session_id: SESSION.to_string(),
    })
}

/// What the caller is asked as, for `operation`.
fn the_caller_for(operation: KeyOperation) -> KeyAsking {
    KeyAsking::Caller {
        operator: "testuser".to_string(),
        session_id: Some(SESSION.to_string()),
        operation,
        wait: PromptWait::MidSession,
    }
}

#[tokio::test]
async fn push_worktree_asks_the_caller_with_push_and_the_mid_session_wait_then_pushes() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose remote is reached over SSH, and a key the gate can make usable
    let gate = ARecordingGate::answering(Ok(()));
    let session = a_session_with(gate.clone(), Some(THE_REMOTE));

    // When the operator pushes the session's worktree
    session
        .service
        .push_worktree(a_request())
        .await
        .expect("the push succeeds");

    // Then the gate was asked first — as the session's OS user, for the configured SSH host, the
    // caller asked about this session's push — and the push reached origin
    assert_eq!(
        gate.asked(),
        vec![(
            session.os_user.clone(),
            SshDestination::to("git.example.com"),
            the_caller_for(KeyOperation::Push),
        )]
    );
    assert_eq!(
        git(&session.bare, &["log", "-1", "--format=%s", "main"]),
        "second"
    );
}

#[tokio::test]
async fn pull_worktree_asks_with_the_fetch_context() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose remote is reached over SSH
    let gate = ARecordingGate::answering(Ok(()));
    let session = a_session_with(gate.clone(), Some(THE_REMOTE));

    // When the operator pulls it
    let _ = session.service.pull_worktree(a_request()).await;

    // Then the caller was asked about a fetch
    let asked: Vec<KeyAsking> = gate.asked().into_iter().map(|(_, _, a)| a).collect();
    assert_eq!(asked, vec![the_caller_for(KeyOperation::Fetch)]);
}

#[tokio::test]
async fn a_refused_key_fails_the_push_with_the_gates_reason_before_git_pushes() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a key nobody unlocked
    let gate = ARecordingGate::answering(Err(THE_REFUSAL.to_string()));
    let session = a_session_with(gate, Some(THE_REMOTE));

    // When the operator pushes
    let refused = session
        .service
        .push_worktree(a_request())
        .await
        .expect_err("the key could not be made usable");

    // Then the refusal is the gate's, naming the key and `ssh-add`, and origin is untouched
    assert!(
        refused.message().contains(THE_REFUSAL),
        "{}",
        refused.message()
    );
    assert_eq!(
        git(&session.bare, &["log", "-1", "--format=%s", "main"]),
        "first"
    );
}

#[tokio::test]
async fn a_remote_not_reached_over_ssh_never_asks() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose origin is a local path
    let gate = ARecordingGate::answering(Err("must not be asked".to_string()));
    let session = a_session_with(gate.clone(), None);

    // When the operator pushes
    session
        .service
        .push_worktree(a_request())
        .await
        .expect("a local remote needs no key");

    // Then nobody was asked
    assert_eq!(gate.asked(), Vec::new());
    let _ = &session.worktree;
}
