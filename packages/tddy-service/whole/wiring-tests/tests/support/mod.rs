//! The workflow host the presenters of these suites run on.

use std::sync::Arc;

/// What these presenters run their workflows on: the real engines over the disk filesystem.
pub fn a_workflow_host() -> tddy_presenter::WorkflowHost {
    tddy_presenter::WorkflowHost {
        fs: tddy_fs_testing::disk_fs(),
        engines: Arc::new(tddy_workflow_engine::RecipeEngines),
        logs: Arc::new(tddy_log::ProcessLog),
    }
}
