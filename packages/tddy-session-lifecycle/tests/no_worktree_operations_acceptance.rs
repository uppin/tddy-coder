//! A host given no worktree operations leaves a session's worktree where it is and says so: a
//! delete is refused before anything goes, and a close reports its removal step failed.

use std::path::{Path, PathBuf};

use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::session::{
    close_session_event::Event, CloseSessionOutcome, CloseSessionRequest, CloseSessionStepKind,
    CloseSessionStepState, DeleteSessionRequest, SessionService as SessionServiceTrait,
    StartSessionRequest,
};
use tddy_session_lifecycle::test_util::{test_service, TestDaemon, TEST_TOKEN};
use tokio_stream::StreamExt;

const PROJECT_ID: &str = "019d105b-ac0f-78d3-9a89-409731145a38";

/// A workspace session holding a real worktree, on a daemon given no worktree operations.
struct AWorkspaceSession {
    daemon: TestDaemon,
    session_id: String,
    session_dir: PathBuf,
    worktree: PathBuf,
    _repo: tempfile::TempDir,
    _sessions: tempfile::TempDir,
}

async fn a_workspace_session() -> AWorkspaceSession {
    let repo = a_git_repo_with_one_commit();
    let sessions = tempfile::tempdir().unwrap();
    register_project(sessions.path(), repo.path());
    let daemon = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(tddy_git_testing::repo_git());
    let session_id = daemon
        .start_session(Request::direct(StartSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: PROJECT_ID.to_string(),
            session_type: "workspace".to_string(),
            ..Default::default()
        }))
        .await
        .expect("workspace session must start")
        .into_inner()
        .session_id;
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(sessions.path(), &session_id);
    let worktree = PathBuf::from(
        tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
            .expect("the session is recorded")
            .repo_path
            .expect("the session records its worktree"),
    );
    AWorkspaceSession {
        daemon,
        session_id,
        session_dir,
        worktree,
        _repo: repo,
        _sessions: sessions,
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
            name: "no-worktree-operations".to_string(),
            git_url: "https://example.invalid/no-worktree-operations.git".to_string(),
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

/// The outcome an unconfirmed close of `session` runs to.
async fn the_outcome_of_closing(session: &AWorkspaceSession) -> CloseSessionOutcome {
    let mut events = session
        .daemon
        .close_session(Request::direct(CloseSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: session.session_id.clone(),
            confirmed: false,
            confirmed_fingerprint: String::new(),
        }))
        .await
        .expect("the close is started")
        .into_inner();
    while let Some(event) = events.next().await {
        if let Some(Event::Outcome(outcome)) = event.expect("the close streams its events").event {
            return outcome;
        }
    }
    panic!("the close ended without an outcome");
}

#[tokio::test]
async fn a_delete_is_refused_and_leaves_the_session_and_its_worktree() {
    // Given a workspace session with a worktree of its own
    let session = a_workspace_session().await;

    // When it is deleted
    let refusal = session
        .daemon
        .delete_session(Request::direct(DeleteSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: session.session_id.clone(),
        }))
        .await
        .expect_err("nothing can remove the worktree");

    // Then the delete is refused by name and nothing was removed
    assert_eq!(refusal.code, Code::FailedPrecondition);
    assert!(
        refusal.message.contains("no worktree operations"),
        "{}",
        refusal.message
    );
    assert!(session.session_dir.is_dir(), "the session must be left");
    assert!(session.worktree.is_dir(), "the worktree must be left");
}

#[tokio::test]
async fn a_close_reports_its_removal_failed_and_records_no_removal() {
    // Given a workspace session with a worktree of its own
    let session = a_workspace_session().await;

    // When it is closed
    let outcome = the_outcome_of_closing(&session).await;

    // Then the removal step failed by name, and no removal is recorded
    let removal = outcome
        .failed_steps
        .iter()
        .find(|step| step.kind == CloseSessionStepKind::Remove as i32)
        .expect("the removal step is reported");
    assert_eq!(removal.state(), CloseSessionStepState::Failed);
    assert!(
        removal.message.contains("no worktree operations"),
        "{}",
        removal.message
    );
    assert!(session.worktree.is_dir(), "the worktree must be left");
    assert!(
        !session.session_dir.join("worktree-removed").exists(),
        "a removal that did not happen is not recorded"
    );
}
