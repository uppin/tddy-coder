//! Smoke test: `TddSmallWorkflowHooks` wires [`RunnerHooks`] without panicking on trivial calls.

mod support;

use std::sync::Arc;

use tddy_graph::context::Context;
use tddy_graph::hooks::RunnerHooks;
use tddy_workflow_recipes::{TddSmallRecipe, TddSmallWorkflowHooks};
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifest;

#[test]
fn tdd_small_hooks_before_task_unknown_task_is_noop() {
    // Given
    let recipe: Arc<dyn tddy_workflow_engine_api::api::WorkflowRecipe> = Arc::new(
        TddSmallRecipe::new(support::unused_worktree_setup(), tddy_fs_testing::disk_fs()),
    );
    let manifest: Arc<dyn SessionArtifactManifest> = Arc::new(TddSmallRecipe::new(
        support::unused_worktree_setup(),
        tddy_fs_testing::disk_fs(),
    ));
    let hooks = TddSmallWorkflowHooks::new(
        support::unused_worktree_setup(),
        recipe,
        manifest,
        tddy_fs_testing::disk_fs(),
    );
    let ctx = Context::new();

    // When / Then — must not error for unknown tasks
    hooks
        .before_task("nonexistent-task", &ctx)
        .expect("unknown task should be ignored");
}
