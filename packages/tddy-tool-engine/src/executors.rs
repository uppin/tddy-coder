//! The executors this engine answers the `Lsp*`, `ReadLints` and `restructure_*` tools with.
//!
//! The ports are the tool-call relay's interface (`tddy_toolcall_api`). The process that hosts the
//! engine registers an implementation before serving tool calls; with none registered the tools
//! answer that no language server, or no warm index, is available. A host that also serves the
//! relay registers the same executor there.

use std::sync::{Arc, OnceLock};

use tddy_toolcall_api::api::lsp::LspExecutor;
use tddy_toolcall_api::api::restructure::RestructureExecutor;

static LSP: OnceLock<Arc<dyn LspExecutor>> = OnceLock::new();
static RESTRUCTURE: OnceLock<Arc<dyn RestructureExecutor>> = OnceLock::new();

/// Register the process-wide LSP executor. The first registration wins.
pub fn register_lsp_executor(executor: Arc<dyn LspExecutor>) {
    let _ = LSP.set(executor);
}

/// Register the process-wide restructure executor. The first registration wins.
pub fn register_restructure_executor(executor: Arc<dyn RestructureExecutor>) {
    let _ = RESTRUCTURE.set(executor);
}

pub(crate) fn lsp_executor() -> Option<Arc<dyn LspExecutor>> {
    LSP.get().cloned()
}

pub(crate) fn restructure_executor() -> Option<Arc<dyn RestructureExecutor>> {
    RESTRUCTURE.get().cloned()
}
