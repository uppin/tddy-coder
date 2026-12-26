//! Acceptance tests: where a `workspace` session (no agent) runs, beyond the worktree it cuts.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Daemon — `StartSession` for a
//! `workspace` session. NewSessionModal's **Shell** kind starts a workspace session and opens a
//! Bash or tmux tab on it, in one of three places: a new worktree (today's placement), an existing
//! directory (`repo_path`), or the OS user's home directory (`home_directory`). The last two adopt a
//! directory the daemon did not create, so no project is needed and neither close nor delete may
//! ever remove it.
//!
//! The target placement (`target` on a workspace start) is in `remote_target_session_acceptance.rs`,
//! beside the stand-in ssh machine it needs.

mod agent_registry_support;
mod cli_harness_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_core::session_metadata::read_session_metadata_on;
use tddy_rpc::{Code, Request};
use tddy_service::proto::session::{
    DeleteSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

use agent_registry_support::builtin_yaml_as;
use cli_harness_support::{
    a_daemon_config, create_test_repo_with_origin, register_project, session_host, VALID_TOKEN,
};

const TEST_PROJECT_ID: &str = "workspace-placement-project";
/// An agent session type the daemon serves (`claude.yaml` under another id), for the refusal of
/// `home_directory` on anything but a workspace.
const AGENT_ID: &str = "acme";
const AGENT_SESSION_TYPE: &str = "acme-cli";

// ---------------------------------------------------------------------------
// The world
// ---------------------------------------------------------------------------

/// A daemon serving the current OS user, with one registered project.
struct ADaemon {
    service: Arc<DaemonSessionHost>,
    sessions_base: PathBuf,
    _repo_dir: tempfile::TempDir,
    _sessions_dir: tempfile::TempDir,
    _stub_dir: tempfile::TempDir,
}

fn a_daemon() -> ADaemon {
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_dir = tempfile::tempdir().unwrap();
    let sessions_base = std::fs::canonicalize(sessions_dir.path()).unwrap();
    register_project(
        &sessions_base.join("projects"),
        repo_dir.path(),
        TEST_PROJECT_ID,
    );
    let tools = sessions_base.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::write(tools.join("acme.yaml"), builtin_yaml_as("claude", AGENT_ID)).unwrap();
    let stub_dir = tempfile::tempdir().unwrap();
    let stub = stub_dir.path().join(AGENT_ID);
    tddy_testing_commons::remote_target::write_executable(&stub, "#!/bin/sh\nexec cat\n");
    let service = Arc::new(session_host(
        a_daemon_config(),
        AGENT_SESSION_TYPE,
        &stub,
        sessions_base.clone(),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
    ));
    service.install_sandbox_rpc_bridge();
    ADaemon {
        service,
        sessions_base,
        _repo_dir: repo_dir,
        _sessions_dir: sessions_dir,
        _stub_dir: stub_dir,
    }
}

/// A workspace start with no project and no placement: each test adds the one it is about.
fn a_workspace_start() -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        session_type: "workspace".to_string(),
        ..Default::default()
    }
}

/// A directory the daemon did not create, holding one file, standing for an existing checkout.
fn an_existing_directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("KEEP.md"), "not the daemon's\n").unwrap();
    directory
}

/// The current OS user's home directory, as the passwd database names it, canonicalized.
fn this_users_home() -> PathBuf {
    let pw = unsafe { libc::getpwuid(libc::getuid()) };
    assert!(!pw.is_null(), "current uid must resolve to a passwd entry");
    let home = unsafe { std::ffi::CStr::from_ptr((*pw).pw_dir) }
        .to_string_lossy()
        .into_owned();
    std::fs::canonicalize(home).expect("the user's home directory resolves")
}

fn canonical(path: &Path) -> String {
    std::fs::canonicalize(path)
        .expect("the directory resolves")
        .to_string_lossy()
        .into_owned()
}

impl ADaemon {
    async fn start(&self, req: StartSessionRequest) -> Result<String, (Code, String)> {
        self.service
            .start_session(Request::direct(req))
            .await
            .map(|started| started.into_inner().session_id)
            .map_err(|status| (status.code(), status.message().to_string()))
    }

    async fn delete(&self, session_id: &str) {
        self.service
            .delete_session(Request::direct(DeleteSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.to_string(),
            }))
            .await
            .expect("a workspace session is deleted");
    }

    /// The directory the session recorded it runs in (`.session.yaml` `repo_path`).
    fn directory_of(&self, session_id: &str) -> Option<String> {
        read_session_metadata_on(
            &tddy_fs::DiskFs,
            &self.sessions_base.join("sessions").join(session_id),
        )
        .expect(".session.yaml is written")
        .repo_path
    }
}

// ---------------------------------------------------------------------------
// The home directory
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_home_directory_workspace_runs_in_the_os_users_home() {
    // Given
    let daemon = a_daemon();

    // When
    let session_id = daemon
        .start(StartSessionRequest {
            project_id: TEST_PROJECT_ID.to_string(),
            home_directory: true,
            ..a_workspace_start()
        })
        .await
        .expect("a home-directory workspace starts");

    // Then
    assert_eq!(
        daemon.directory_of(&session_id),
        Some(this_users_home().to_string_lossy().into_owned())
    );
}

#[tokio::test]
async fn a_home_directory_workspace_needs_no_project() {
    // Given
    let daemon = a_daemon();

    // When
    let started = daemon
        .start(StartSessionRequest {
            home_directory: true,
            ..a_workspace_start()
        })
        .await;

    // Then
    assert_eq!(
        started.map(|session_id| daemon.directory_of(&session_id)),
        Ok(Some(this_users_home().to_string_lossy().into_owned()))
    );
}

#[tokio::test]
async fn home_directory_with_a_repo_path_is_refused_naming_the_field() {
    // Given
    let daemon = a_daemon();
    let directory = an_existing_directory();

    // When
    let refusal = daemon
        .start(StartSessionRequest {
            home_directory: true,
            repo_path: directory.path().to_string_lossy().into_owned(),
            ..a_workspace_start()
        })
        .await
        .expect_err("home_directory and repo_path together are refused");

    // Then
    assert_eq!(
        (refusal.0, refusal.1.contains("home_directory")),
        (Code::InvalidArgument, true),
        "{refusal:?}"
    );
}

#[tokio::test]
async fn home_directory_with_a_branch_is_refused_naming_the_field() {
    // Given
    let daemon = a_daemon();

    // When
    let refusal = daemon
        .start(StartSessionRequest {
            project_id: TEST_PROJECT_ID.to_string(),
            home_directory: true,
            branch_worktree_intent: "new_branch_from_base".to_string(),
            new_branch_name: "shell-work".to_string(),
            ..a_workspace_start()
        })
        .await
        .expect_err("home_directory and a branch together are refused");

    // Then
    assert_eq!(
        (refusal.0, refusal.1.contains("home_directory")),
        (Code::InvalidArgument, true),
        "{refusal:?}"
    );
}

#[tokio::test]
async fn home_directory_on_an_agent_session_is_refused_naming_the_field() {
    // Given
    let daemon = a_daemon();

    // When
    let refusal = daemon
        .start(StartSessionRequest {
            project_id: TEST_PROJECT_ID.to_string(),
            session_type: AGENT_SESSION_TYPE.to_string(),
            model: "acme-1".to_string(),
            home_directory: true,
            ..a_workspace_start()
        })
        .await
        .expect_err("home_directory on an agent session is refused");

    // Then
    assert_eq!(
        (refusal.0, refusal.1.contains("home_directory")),
        (Code::InvalidArgument, true),
        "{refusal:?}"
    );
}

// ---------------------------------------------------------------------------
// An existing directory
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_workspace_started_on_an_existing_directory_runs_in_it() {
    // Given
    let daemon = a_daemon();
    let directory = an_existing_directory();

    // When
    let session_id = daemon
        .start(StartSessionRequest {
            project_id: TEST_PROJECT_ID.to_string(),
            repo_path: directory.path().to_string_lossy().into_owned(),
            ..a_workspace_start()
        })
        .await
        .expect("a workspace on an existing directory starts");

    // Then it runs there, not in a worktree cut for it
    assert_eq!(
        daemon.directory_of(&session_id),
        Some(canonical(directory.path()))
    );
}

#[tokio::test]
async fn a_workspace_on_an_existing_directory_needs_no_project() {
    // Given
    let daemon = a_daemon();
    let directory = an_existing_directory();

    // When
    let started = daemon
        .start(StartSessionRequest {
            repo_path: directory.path().to_string_lossy().into_owned(),
            ..a_workspace_start()
        })
        .await;

    // Then
    assert_eq!(
        started.map(|session_id| daemon.directory_of(&session_id)),
        Ok(Some(canonical(directory.path())))
    );
}

#[tokio::test]
async fn deleting_a_workspace_on_an_existing_directory_keeps_the_directory() {
    // Given a workspace session adopted, without a project, a directory the daemon did not create
    let daemon = a_daemon();
    let directory = an_existing_directory();
    let session_id = daemon
        .start(StartSessionRequest {
            repo_path: directory.path().to_string_lossy().into_owned(),
            ..a_workspace_start()
        })
        .await
        .expect("a workspace on an existing directory starts");

    // When
    daemon.delete(&session_id).await;

    // Then the session is gone and the directory, with what it held, is not
    assert_eq!(
        (
            daemon
                .sessions_base
                .join("sessions")
                .join(&session_id)
                .exists(),
            directory.path().join("KEEP.md").is_file(),
        ),
        (false, true)
    );
}
