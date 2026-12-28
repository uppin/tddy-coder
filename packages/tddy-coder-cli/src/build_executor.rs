//! Registers a build-engine-backed [`tddy_core::toolcall::BuildExecutor`] so that relayed
//! `build` / `build-list` requests (via `TDDY_SOCKET`) are served co-located with the worktree.
//!
//! `tddy-core` owns the extension point and has no build dependency; the engine comes from this
//! binary's wiring, constructed over the build engine's port.

use std::path::Path;
use std::sync::Arc;

use tddy_build::api::{
    BuildEngine, BuildListQuery as EngineListQuery, BuildMode, BuildRequest, BuildTargetLister as _,
};
use tddy_core::toolcall::{register_build_executor, BuildExecutor, BuildListQuery, BuildOptions};

struct TddyBuildExecutor {
    engine: Arc<dyn BuildEngine>,
}

impl BuildExecutor for TddyBuildExecutor {
    fn build_list(
        &self,
        repo_dir: &Path,
        query: &BuildListQuery,
    ) -> Result<serde_json::Value, String> {
        let q = EngineListQuery {
            query: query.query.clone(),
            limit: query.limit,
            offset: query.offset,
        };
        self.engine.list(repo_dir, &q).map_err(|e| e.to_string())
    }

    fn build(
        &self,
        repo_dir: &Path,
        target: &str,
        opts: &BuildOptions,
    ) -> Result<serde_json::Value, String> {
        // We are called from `spawn_blocking`; block on the async build path using
        // the surrounding runtime.
        tokio::runtime::Handle::current()
            .block_on(self.engine.build(BuildRequest {
                repo_root: repo_dir.to_path_buf(),
                target: target.to_string(),
                no_cache: opts.no_cache,
                dry_run: opts.dry_run,
                // The relayed build is the session's unconfined default, as `build_json`
                // served it; a hermetic run asks for it through the CLI, which refuses to
                // relay the flag.
                hermetic: false,
                mode: BuildMode::Compile,
                registry: Arc::new(tddy_bsp::plugin_registry()),
            }))
            .map_err(|e| e.to_string())
    }
}

/// Register the build executor (idempotent — first registration wins), over the build engine
/// this binary's wiring runs.
pub fn register(engine: Arc<dyn BuildEngine>) {
    register_build_executor(Arc::new(TddyBuildExecutor { engine }));
}
