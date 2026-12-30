//! Language-server extension point: the process-wide slot for the [`LspExecutor`].
//!
//! The port and its query value are the relay's interface (`crate::api::lsp`). The binary that owns
//! a session (`tddy-coder`, or the daemon) registers a concrete executor here before serving tool
//! calls, so relayed `Lsp*` requests are answered co-located with the worktree. This mirrors
//! [`super::build`] exactly.

use std::sync::{Arc, OnceLock};

pub use crate::api::lsp::{LspExecutor, LspQuery};

static REGISTERED: OnceLock<Arc<dyn LspExecutor>> = OnceLock::new();

/// Register the process-wide LSP executor. The first registration wins.
pub fn register_lsp_executor(executor: Arc<dyn LspExecutor>) {
    let _ = REGISTERED.set(executor);
}

/// The registered executor, if any.
pub fn lsp_executor() -> Option<Arc<dyn LspExecutor>> {
    REGISTERED.get().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    struct NamedExecutor(&'static str);

    impl NamedExecutor {
        fn payload(&self) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({ "name": self.0 }))
        }
    }

    impl LspExecutor for NamedExecutor {
        fn is_available(&self, _repo_dir: &Path) -> bool {
            true
        }
        fn diagnostics(
            &self,
            _repo_dir: &Path,
            _query: &LspQuery,
        ) -> Result<serde_json::Value, String> {
            self.payload()
        }
        fn definition(
            &self,
            _repo_dir: &Path,
            _query: &LspQuery,
        ) -> Result<serde_json::Value, String> {
            self.payload()
        }
        fn references(
            &self,
            _repo_dir: &Path,
            _query: &LspQuery,
        ) -> Result<serde_json::Value, String> {
            self.payload()
        }
        fn hover(&self, _repo_dir: &Path, _query: &LspQuery) -> Result<serde_json::Value, String> {
            self.payload()
        }
        fn symbols(
            &self,
            _repo_dir: &Path,
            _query: &LspQuery,
        ) -> Result<serde_json::Value, String> {
            self.payload()
        }
        fn workspace_diagnostics(&self, _repo_dir: &Path) -> Result<serde_json::Value, String> {
            self.payload()
        }
    }

    // A single test drives the process-global registry: it must be empty first, and the
    // first registration must win. Splitting these would race on the shared `OnceLock`.
    #[test]
    fn the_first_registered_lsp_executor_wins_and_none_is_returned_before_registration() {
        // Given a process with no LSP executor registered yet
        assert!(lsp_executor().is_none());

        // When two executors are registered in turn
        register_lsp_executor(Arc::new(NamedExecutor("first")));
        register_lsp_executor(Arc::new(NamedExecutor("second")));

        // Then the first registration wins
        let executor = lsp_executor().expect("an executor to be registered");
        let query = LspQuery {
            target: "some:target".to_string(),
            file: "src/lib.rs".to_string(),
            line: 0,
            character: 0,
            symbol_query: None,
        };
        let payload = executor
            .diagnostics(Path::new("/repo"), &query)
            .expect("diagnostics");
        assert_eq!(payload, serde_json::json!({ "name": "first" }));
    }
}
