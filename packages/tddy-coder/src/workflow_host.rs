//! What this binary's presenters run their workflows on.

use std::sync::Arc;

use tddy_core::{ProcessLog, RecipeEngines, WorkflowHost};
use tddy_fs_contract::Fs;

/// The workflow engines and this process's log sink, over `fs`.
pub(crate) fn workflow_host(fs: Arc<dyn Fs>) -> WorkflowHost {
    WorkflowHost {
        fs,
        engines: Arc::new(RecipeEngines),
        logs: Arc::new(ProcessLog),
    }
}
