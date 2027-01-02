//! Acceptance test: the recipes set a session's worktree up through `SessionWorktreeSetup`, the port
//! they are built with.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::store::write_changeset_on;
use tddy_changeset_format::changeset::model::Changeset;
use tddy_graph::context::Context;
use tddy_graph::hooks::RunnerHooks;
use tddy_session_worktree_api::api::session_worktrees::SessionWorktreeSetup;
use tddy_workflow_recipes::{TddRecipe, TddWorkflowHooks};
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

/// What one set-up was asked for: the repository root, the session directory and the chain base.
type SetupRequest = (PathBuf, PathBuf, Option<String>);

/// Keeps what it was asked and answers as the test decided.
#[derive(Debug)]
struct RecordingWorktreeSetup {
    answer: Result<PathBuf, String>,
    asked: Mutex<Vec<SetupRequest>>,
}

impl RecordingWorktreeSetup {
    fn answering(answer: Result<PathBuf, String>) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
        })
    }

    fn asked(&self) -> Vec<SetupRequest> {
        self.asked.lock().unwrap().clone()
    }
}

impl SessionWorktreeSetup for RecordingWorktreeSetup {
    fn set_up_with_optional_chain_base(
        &self,
        repo_root: &Path,
        session_dir: &Path,
        optional_chain_base_ref: Option<&str>,
    ) -> Result<PathBuf, String> {
        self.asked.lock().unwrap().push((
            repo_root.to_path_buf(),
            session_dir.to_path_buf(),
            optional_chain_base_ref.map(str::to_string),
        ));
        self.answer.clone()
    }
}

/// A repository with a planned session chained onto `origin/feature/parent`.
struct PlannedSession {
    repo: PathBuf,
    output_dir: PathBuf,
    session_dir: PathBuf,
}

impl PlannedSession {
    fn new(label: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("worktree-port-{}-{}", label, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = root.join("repo");
        let output_dir = repo.join("work");
        let session_dir = root.join("session");
        for dir in [&repo.join(".git"), &output_dir, &session_dir] {
            std::fs::create_dir_all(dir).expect("create the session's directories");
        }
        let changeset = Changeset {
            worktree_integration_base_ref: Some("origin/feature/parent".to_string()),
            ..Changeset::default()
        };
        write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &changeset)
            .expect("write the changeset");
        let prd = the_recipe(RecordingWorktreeSetup::answering(Ok(PathBuf::new())))
            .primary_document_basename()
            .expect("the tdd recipe names its primary document");
        std::fs::write(session_dir.join(prd), "# A feature\n").expect("write the plan");
        Self {
            repo,
            output_dir,
            session_dir,
        }
    }

    /// The context `acceptance-tests` is entered with.
    fn context(&self, backend_name: &str) -> Context {
        let context = Context::new();
        context.set_sync("session_dir", self.session_dir.clone());
        context.set_sync("output_dir", self.output_dir.clone());
        context.set_sync("backend_name", backend_name.to_string());
        context
    }
}

fn the_recipe(worktrees: Arc<dyn SessionWorktreeSetup>) -> Arc<TddRecipe> {
    Arc::new(TddRecipe::new(worktrees, tddy_fs_testing::disk_fs()))
}

fn the_hooks(worktrees: Arc<dyn SessionWorktreeSetup>) -> TddWorkflowHooks {
    let recipe = the_recipe(worktrees.clone());
    TddWorkflowHooks::new(
        worktrees,
        recipe.clone(),
        recipe,
        tddy_fs_testing::disk_fs(),
    )
}

#[test]
fn acceptance_tests_sets_the_worktree_up_from_the_repo_root_and_chain_base_and_switches_to_it() {
    // Given
    let session = PlannedSession::new("set-up");
    let worktree = session.repo.join(".worktrees").join("feature");
    let worktrees = RecordingWorktreeSetup::answering(Ok(worktree.clone()));
    let context = session.context("claude");

    // When
    the_hooks(worktrees.clone())
        .before_task("acceptance-tests", &context)
        .expect("the goal starts");

    // Then
    assert_eq!(
        worktrees.asked(),
        vec![(
            session.repo.clone(),
            session.session_dir.clone(),
            Some("origin/feature/parent".to_string())
        )]
    );
    assert_eq!(context.get_sync::<PathBuf>("worktree_dir"), Some(worktree));
}

#[test]
fn a_refused_worktree_set_up_fails_the_goal_with_its_reason() {
    // Given
    let session = PlannedSession::new("refused");
    let worktrees = RecordingWorktreeSetup::answering(Err("the base does not exist".to_string()));

    // When
    let failure = the_hooks(worktrees)
        .before_task("acceptance-tests", &session.context("claude"))
        .expect_err("the goal fails");

    // Then
    assert_eq!(
        failure.to_string(),
        "worktree creation failed: the base does not exist"
    );
}

#[test]
fn the_stub_backend_asks_for_no_worktree() {
    // Given
    let session = PlannedSession::new("stub");
    let worktrees = RecordingWorktreeSetup::answering(Ok(session.repo.join("unused")));
    let context = session.context("stub");

    // When
    the_hooks(worktrees.clone())
        .before_task("acceptance-tests", &context)
        .expect("the goal starts");

    // Then
    assert_eq!(worktrees.asked(), Vec::<SetupRequest>::new());
    assert_eq!(
        context.get_sync::<PathBuf>("worktree_dir"),
        Some(session.output_dir)
    );
}
