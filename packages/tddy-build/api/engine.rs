//! The build-engine port: what a caller of `tddy-build` drives it through without the engine.
//!
//! The deep module holds the machinery — discovery over disk, the action graph, the executor and
//! the content-addressed cache. Its callers (the BSP build server, the coder's relay executor, the
//! LSP executor, the VM image builder) name none of that: they are handed a
//! [`BuildEngine`] (or, where they only list targets, a [`BuildTargetLister`]) and call the
//! port. The binaries that run builds — `tddy-coder-cli`, `tddy-tools-cli`, `tddy-daemon`,
//! `tddy-vm-build` — construct the real engine and inject it.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde_json::Value;

use crate::api::capabilities::BuildMode;
use crate::api::error::BuildError;
use crate::api::manifest::{BuildManifest, BuildTarget};
use crate::api::plugin::PluginRegistry;
use crate::api::proto::BuildAction;
use crate::api::sandbox::ActionSandbox;

/// Filters for a build-target listing.
#[derive(Debug, Clone, Default)]
pub struct BuildListQuery {
    pub query: Option<String>,
    pub limit: Option<usize>,
    pub offset: usize,
}

/// One build run's knobs: what to build, how, and whether the cache is consulted. The engine's
/// own filesystem, tools and sandbox are the wiring's choice at construction.
#[derive(Clone)]
pub struct BuildRequest {
    /// The repository root the `BUILD.yaml` manifests are discovered under. Action specs require
    /// absolute input `host_path`s, so this must be absolute.
    pub repo_root: PathBuf,
    /// The target id to build.
    pub target: String,
    /// Bypass the action cache (read and write).
    pub no_cache: bool,
    /// Emit the planned argv per action without executing anything.
    pub dry_run: bool,
    /// Run every action hermetically, as if each declared `sandbox: true`. Needs an engine
    /// constructed with an [`ActionSandbox`]; without one the run is refused, never silently
    /// unconfined.
    pub hermetic: bool,
    /// The lifecycle to build `target` with; its dependencies are always compiled.
    pub mode: BuildMode,
    /// The plugins each target's `config.type` lowers through.
    pub registry: std::sync::Arc<PluginRegistry>,
}

/// Lists a repository's build targets — the read half of the engine.
pub trait BuildTargetLister: Send + Sync {
    /// Discover and list the build targets under `repo_root` as
    /// `{"targets":[…],"total":N,"offset":X,"limit":Y}`.
    fn list(&self, repo_root: &Path, query: &BuildListQuery) -> Result<Value, BuildError>;
}

/// The build engine's operations: discovery, lowering, listing and building.
#[async_trait]
pub trait BuildEngine: BuildTargetLister {
    /// Discover the `BUILD.yaml` manifests under `repo_root`, each with its path.
    fn discover(&self, repo_root: &Path) -> Result<Vec<(PathBuf, BuildManifest)>, BuildError>;

    /// Lower `target`'s actions for `mode`, in declaration order.
    fn lower(
        &self,
        target: &BuildTarget,
        mode: BuildMode,
        registry: &PluginRegistry,
    ) -> Result<Vec<BuildAction>, BuildError>;

    /// Build `target` in `request.mode` (dependencies and group members first) and return the
    /// build record as JSON (`status`, `target`, `actions`).
    async fn build(&self, request: BuildRequest) -> Result<Value, BuildError>;
}
