//! The ports a real build runs through, shared by the wiring suites.

use std::sync::Arc;

use tddy_actions::tool::ProcessToolHost;
use tddy_actions::ProcessRuntime;
use tddy_build::executor::ExecuteOptions;
use tddy_task_api::api::TasksFactory;

/// A cached, unconfined run over the real disk and real processes, as the binaries wire it,
/// with its tasks spawned on `tasks`.
pub fn execute_options(tasks: Arc<dyn TasksFactory>) -> ExecuteOptions {
    ExecuteOptions::on(
        Arc::new(tddy_fs_testing::DiskFs),
        tasks,
        Arc::new(ProcessRuntime),
        Arc::new(ProcessToolHost::new(Arc::new(tddy_fs_testing::DiskFs))),
    )
}
