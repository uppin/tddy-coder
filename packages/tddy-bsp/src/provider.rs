//! The enriched [`tddy_session_catalog::BuildCatalogProvider`] over the injected build engine.
//!
//! `tddy-session-catalog` owns the port and has no build dependency; the concrete provider
//! lives here and projects each `BUILD.yaml` target into a rich catalog entry. Registered on
//! worktree-open by the session owner (tddy-coder / daemon) with the build engine their
//! wiring runs.

use std::path::Path;
use std::sync::Arc;

use tddy_build_api::api::{resolve_target_metadata, BuildAction, BuildEngine, BuildMode};
use tddy_session_catalog::{
    register_build_catalog_provider, BuildCatalogProvider, BuildTargetCatalogEntry,
    CatalogCapabilities,
};

use crate::plugins::plugin_registry;

struct TddyBuildCatalogProvider {
    /// The build engine the host wiring runs: this provider discovers and lowers through it.
    engine: Arc<dyn BuildEngine>,
}

impl BuildCatalogProvider for TddyBuildCatalogProvider {
    fn discover(&self, repo_root: &Path) -> Result<Vec<BuildTargetCatalogEntry>, String> {
        let manifests = self.engine.discover(repo_root).map_err(|e| e.to_string())?;
        let registry = plugin_registry();
        let mut entries = Vec::new();
        for (manifest_path, manifest) in manifests {
            let source_path = manifest_path.display().to_string();
            let base_dir = manifest_base_dir(repo_root, &manifest_path);
            for target in manifest.targets {
                let package = target.id.split(':').next().unwrap_or("").to_string();
                let target_type = target.config.as_ref().map(|c| c.r#type.clone());
                let meta = resolve_target_metadata(&target);

                // Derive sources/outputs by lowering the compile actions. A target that fails to
                // lower (e.g. a not-yet-registered type) still lists — with empty sources/outputs —
                // rather than aborting the whole discovery.
                let (sources, outputs) =
                    match self.engine.lower(&target, BuildMode::Compile, &registry) {
                        Ok(actions) => collect_sources_outputs(&actions),
                        Err(_) => (Vec::new(), Vec::new()),
                    };

                entries.push(BuildTargetCatalogEntry {
                    id: target.id,
                    name: target.name,
                    package,
                    target_type,
                    base_dir: base_dir.clone(),
                    tags: meta.tags,
                    languages: meta.languages,
                    deps: target.deps,
                    sources,
                    outputs,
                    capabilities: CatalogCapabilities {
                        compile: meta.capabilities.compile,
                        test: meta.capabilities.test,
                        run: meta.capabilities.run,
                        debug: meta.capabilities.debug,
                    },
                    source_path: source_path.clone(),
                });
            }
        }
        Ok(entries)
    }
}

/// The directory of `manifest_path`, relative to `repo_root` (e.g. `packages/foo`). `None` when the
/// manifest sits at the repo root or the relative path cannot be computed.
fn manifest_base_dir(repo_root: &Path, manifest_path: &Path) -> Option<String> {
    let dir = manifest_path.parent()?;
    let rel = dir.strip_prefix(repo_root).ok()?;
    let rel = rel.to_string_lossy();
    if rel.is_empty() {
        None
    } else {
        Some(rel.into_owned())
    }
}

/// Collect the union of the lowered actions' input globs (sources) and declared output paths.
fn collect_sources_outputs(actions: &[BuildAction]) -> (Vec<String>, Vec<String>) {
    let mut sources = Vec::new();
    let mut outputs = Vec::new();
    for action in actions {
        for file_set in &action.inputs {
            for include in &file_set.include {
                if !sources.contains(include) {
                    sources.push(include.clone());
                }
            }
        }
        for output in &action.outputs {
            if !outputs.contains(&output.path) {
                outputs.push(output.path.clone());
            }
        }
    }
    (sources, outputs)
}

/// The provider the wiring registers, exposed for its wiring-level acceptance tests.
pub fn build_catalog_provider(
    engine: Arc<dyn BuildEngine>,
) -> Arc<dyn tddy_session_catalog::BuildCatalogProvider> {
    Arc::new(TddyBuildCatalogProvider { engine })
}

/// Register the build-catalog provider (idempotent — first registration wins), over the build
/// engine the host's wiring runs.
pub fn register_catalog_provider(engine: Arc<dyn BuildEngine>) {
    register_build_catalog_provider(build_catalog_provider(engine));
}
