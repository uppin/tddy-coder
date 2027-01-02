//! The presenter's plan refinement over a real repository: the full workflow goes on to cut a
//! worktree, so it runs here, where the real git plumbing may be named.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_coder::{AppMode, Presenter, UserIntent};
use tddy_core::{
    backend::{CodingBackend, InvokeRequest, InvokeResponse},
    BackendError, PresenterEvent, SharedBackend, StubBackend,
};
use tddy_workflow_recipes::TddRecipe;

/// Backend that fails plan invocations when working_dir is not a git repo.
/// Used to enforce that plan refinement uses repo_path (not session_dir.parent()) when session_dir
/// is under sessions.
struct AssertingRepoBackend {
    inner: StubBackend,
}

#[async_trait]
impl CodingBackend for AssertingRepoBackend {
    fn submit_channel(&self) -> Option<&tddy_core::toolcall::SubmitResultChannel> {
        self.inner.submit_channel()
    }

    async fn invoke(&self, request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
        if request.goal_id.as_str() == "plan" {
            if let Some(ref wd) = request.working_dir {
                let git_dir = wd.join(".git");
                if !git_dir.exists() {
                    return Err(BackendError::InvocationFailed(format!(
                        "plan working_dir must be a git repo (expected .git at {:?})",
                        git_dir
                    )));
                }
            }
        }
        self.inner.invoke(request).await
    }

    fn name(&self) -> &str {
        "asserting-repo"
    }
}

fn run_git(repo: &Path, args: &[&str]) {
    let out = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(repo)
        .output()
        .expect("git command");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A repository with `origin/master`, under a base directory of its own.
fn a_repo_with_origin_master() -> (tempfile::TempDir, PathBuf) {
    // Absolute before this test changes the working directory: Bazel hands a runfiles-relative
    // stub path, which would otherwise resolve under the repository.
    std::env::set_var("TDDY_GIT_BIN", tddy_workspace_bins::git_stub::program());
    let base = tempfile::tempdir().expect("base dir");
    let repo = base.path().join("repo");
    std::fs::create_dir_all(&repo).expect("create repo dir");
    run_git(&repo, &["init"]);
    run_git(&repo, &["config", "user.email", "test@test.com"]);
    run_git(&repo, &["config", "user.name", "Test"]);
    std::fs::write(repo.join("README"), "initial").expect("write README");
    run_git(&repo, &["add", "README"]);
    run_git(&repo, &["commit", "-m", "initial"]);
    run_git(&repo, &["branch", "-M", "master"]);
    run_git(&repo, &["remote", "add", "origin", repo.to_str().unwrap()]);
    run_git(&repo, &["push", "-u", "origin", "master"]);
    (base, repo)
}

/// When session_dir is under sessions (output_dir "."), RefinePlan must use repo_path from
/// changeset for output_dir, not session_dir.parent(). AssertingRepoBackend fails if plan
/// working_dir lacks .git.
#[test]
fn session_dir_under_sessions_refine_uses_repo_as_working_dir() {
    // Given
    let sessions_base = tempfile::tempdir().expect("sessions base");
    let (_repo_base, repo_dir) = a_repo_with_origin_master();
    let (event_tx, mut events) = tokio::sync::broadcast::channel(256);
    let mut presenter = Presenter::new(
        "stub",
        "default",
        Arc::new(TddRecipe::new(
            tddy_core::git_session_worktree_setup(
                tddy_workspace_bins::git_stub::git_program(),
                Arc::new(tddy_git::GitCli),
                Arc::new(tddy_fs_testing::DiskFs),
            ),
            Arc::new(tddy_fs_testing::DiskFs),
        )),
        sessions_base.path().to_path_buf(),
        tddy_core::WorkflowHost {
            fs: tddy_fs_testing::disk_fs(),
            engines: Arc::new(tddy_core::RecipeEngines),
            logs: Arc::new(tddy_core::ProcessLog),
        },
    )
    .with_broadcast(event_tx);
    let backend = SharedBackend::from_arc(Arc::new(AssertingRepoBackend {
        inner: StubBackend::new(),
    }));
    std::env::set_current_dir(&repo_dir).expect("chdir to repo");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Auth feature".to_string()));
    presenter.start_workflow(
        backend,
        PathBuf::from("."),
        None,
        Some("Auth feature".to_string()),
        None,
        None,
        false,
        Some(uuid::Uuid::now_v7().to_string()),
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    let mut plan_review_count = 0;
    let mut completed = false;
    let mut saw_error_recovery = false;
    while !presenter.is_done() && !saw_error_recovery && iterations < max_iterations {
        presenter.poll_workflow();
        while let Ok(event) = events.try_recv() {
            completed |= matches!(event, PresenterEvent::WorkflowComplete(Ok(_)));
        }
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            plan_review_count += 1;
            if plan_review_count == 1 {
                presenter.handle_intent(UserIntent::RefineSessionDocument);
            } else {
                presenter.handle_intent(UserIntent::ApproveSessionDocument);
            }
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if (matches!(presenter.state().mode, AppMode::MarkdownViewer { .. })
            && presenter.state().plan_refinement_pending)
            || matches!(presenter.state().mode, AppMode::TextInput { .. })
        {
            presenter.handle_intent(UserIntent::AnswerText(
                "Add OAuth support to the plan".to_string(),
            ));
        } else if matches!(presenter.state().mode, AppMode::ErrorRecovery { .. }) {
            saw_error_recovery = true;
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }
    while let Ok(event) = events.try_recv() {
        completed |= matches!(event, PresenterEvent::WorkflowComplete(Ok(_)));
    }

    // Then
    assert!(
        !saw_error_recovery,
        "refine must use repo_path for output_dir when session_dir is under sessions; got ErrorRecovery: {:?}",
        presenter.state().mode
    );
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    assert!(
        plan_review_count >= 2,
        "expected DocumentReview at least twice (initial + after refine)"
    );
    assert!(completed, "expected WorkflowComplete(Ok)");
}
