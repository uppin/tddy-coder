//! A host given no git operations refuses, by name, what needs git, and writes nothing: a start is
//! refused before a session or a worktree exists, and its own listing is refused rather than
//! answered without what git would have said.

use std::path::Path;

use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::session::{
    ListSessionsRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::test_util::{test_service, TestDaemon, TEST_TOKEN};

const PROJECT_ID: &str = "019d105b-ac0f-78d3-9a89-409731145a38";

/// Why every refusal here was given.
const NO_GIT: &str = "this session host was given no git operations";

/// A daemon given no git operations, with one registered project whose repository exists.
struct AHostWithoutGit {
    daemon: TestDaemon,
    repo: tempfile::TempDir,
    sessions: tempfile::TempDir,
}

fn a_host_without_git() -> AHostWithoutGit {
    let repo = a_git_repo_with_one_commit();
    let sessions = tempfile::tempdir().expect("sessions tempdir");
    register_project(sessions.path(), repo.path());
    let daemon = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    );
    AHostWithoutGit {
        daemon,
        repo,
        sessions,
    }
}

fn a_git_repo_with_one_commit() -> tempfile::TempDir {
    let repo = tempfile::tempdir().expect("repo tempdir");
    let path = repo.path();
    run_git(path, &["init", "-q", "-b", "main"]);
    run_git(
        path,
        &["config", "user.email", "acceptance@example.invalid"],
    );
    run_git(path, &["config", "user.name", "Acceptance"]);
    std::fs::write(path.join("README.md"), "acceptance\n").expect("seed file");
    run_git(path, &["add", "README.md"]);
    run_git(path, &["commit", "-qm", "seed"]);
    run_git(path, &["remote", "add", "origin", path.to_str().unwrap()]);
    run_git(path, &["push", "-q", "-u", "origin", "main"]);
    repo
}

fn run_git(cwd: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .status()
        .unwrap_or_else(|e| panic!("git {args:?} failed to run: {e}"));
    assert!(status.success(), "git {args:?} must succeed in {cwd:?}");
}

fn register_project(sessions_base: &Path, repo_path: &Path) {
    tddy_projects::project_storage::write_projects_on(
        &tddy_fs_testing::DiskFs,
        &sessions_base.join("projects"),
        &[tddy_projects::project_storage::ProjectData {
            project_id: PROJECT_ID.to_string(),
            name: "no-git-operations".to_string(),
            git_url: "https://example.invalid/no-git-operations.git".to_string(),
            main_repo_path: repo_path.display().to_string(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: Default::default(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        }],
    )
    .expect("register project");
}

#[tokio::test]
async fn a_start_is_refused_by_name_and_writes_no_session_and_no_worktree() {
    // Given a host with no git operations
    let host = a_host_without_git();

    // When a workspace session is started
    let refusal = host
        .daemon
        .start_session(Request::direct(StartSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: PROJECT_ID.to_string(),
            session_type: "workspace".to_string(),
            ..Default::default()
        }))
        .await
        .expect_err("nothing can cut the worktree");

    // Then it is refused by name, and nothing was written
    assert_eq!(refusal.code, Code::FailedPrecondition);
    assert!(refusal.message.contains(NO_GIT), "{}", refusal.message);
    assert!(
        !host.sessions.path().join("sessions").exists(),
        "no session may be recorded"
    );
    assert!(
        !host.repo.path().join(".worktrees").exists(),
        "no worktree may be cut"
    );
}

#[tokio::test]
async fn the_hosts_own_listing_is_refused_by_name() {
    // Given a host with no git operations
    let host = a_host_without_git();

    // When its sessions are listed
    let refusal = host
        .daemon
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: TEST_TOKEN.to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await
        .expect_err("the listing needs git");

    // Then it is refused by name
    assert_eq!(refusal.code, Code::FailedPrecondition);
    assert!(refusal.message.contains(NO_GIT), "{}", refusal.message);
}
