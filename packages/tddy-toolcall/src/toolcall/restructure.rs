//! Restructure extension point: the env gate and the process-wide slot for the
//! [`RestructureExecutor`] that answers the `restructure_*` session tools.
//!
//! The port, the tool names and the env var are the relay's interface (`crate::api::restructure`).

use std::sync::{Arc, OnceLock};

pub use crate::api::restructure::{
    RestructureExecutor, RESTRUCTURE_TOOLS_ENV, RESTRUCTURE_TOOL_NAMES,
};

/// Whether the restructure tools should be exposed for this session (the `TDDY_RESTRUCTURE_TOOLS`
/// gate). A blank value counts as unset.
pub fn restructure_tools_enabled() -> bool {
    std::env::var(RESTRUCTURE_TOOLS_ENV).is_ok_and(|value| !value.trim().is_empty())
}

/// Whether `tool_name` is one of the six restructure tools.
pub fn is_restructure_tool(tool_name: &str) -> bool {
    RESTRUCTURE_TOOL_NAMES.contains(&tool_name)
}

static REGISTERED: OnceLock<Arc<dyn RestructureExecutor>> = OnceLock::new();

/// Register the process-wide restructure executor. The first registration wins.
pub fn register_restructure_executor(executor: Arc<dyn RestructureExecutor>) {
    let _ = REGISTERED.set(executor);
}

/// The registered executor, if any.
pub fn restructure_executor() -> Option<Arc<dyn RestructureExecutor>> {
    REGISTERED.get().cloned()
}
