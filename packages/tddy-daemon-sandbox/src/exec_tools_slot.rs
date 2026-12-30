//! The exec tools this process was given by its binary: what runs a jailed session's tool call.

use std::sync::{Arc, OnceLock};

use tddy_tool_engine_api::api::exec_tools::ExecTools;

static EXEC_TOOLS: OnceLock<Arc<dyn ExecTools>> = OnceLock::new();

/// Exec tools were already installed in this process; the first ones stay.
#[derive(Debug)]
pub struct ExecToolsAlreadyInstalled;

impl std::fmt::Display for ExecToolsAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the sandbox exec tools are already installed")
    }
}

impl std::error::Error for ExecToolsAlreadyInstalled {}

/// Nothing installed exec tools in this process.
#[derive(Debug)]
pub struct NoExecTools;

impl std::fmt::Display for NoExecTools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no sandbox exec tools are installed in this process")
    }
}

impl std::error::Error for NoExecTools {}

/// Hand this process's exec tools to the sandbox bridge.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation.
/// Until it is called, reaching a jail fails with [`NoExecTools`].
pub fn install_exec_tools(tools: Arc<dyn ExecTools>) -> Result<(), ExecToolsAlreadyInstalled> {
    EXEC_TOOLS.set(tools).map_err(|_| ExecToolsAlreadyInstalled)
}

/// The installed exec tools.
pub fn exec_tools() -> Result<Arc<dyn ExecTools>, NoExecTools> {
    EXEC_TOOLS.get().cloned().ok_or(NoExecTools)
}
