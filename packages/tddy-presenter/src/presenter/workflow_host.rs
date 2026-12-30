//! What a presenter's workflow runs on, handed in by whoever builds the presenter.

use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_log_api::api::SessionLogs;
use tddy_workflow_engine_api::api::WorkflowEngines;

/// The filesystem, the workflow engines and the log sink of a presenter's workflow.
///
/// It has no default: a caller that injects nothing does not compile.
#[derive(Clone)]
pub struct WorkflowHost {
    pub fs: Arc<dyn Fs>,
    pub engines: Arc<dyn WorkflowEngines>,
    pub logs: Arc<dyn SessionLogs>,
}
