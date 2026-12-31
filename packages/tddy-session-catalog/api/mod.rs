//! The interface of `tddy-session-catalog`: the build-target discovery port, the catalog values,
//! and the port over the per-session catalog.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// The lifecycle capabilities of a build target (BSP `BuildTargetCapabilities`), as primitive bools
/// so the catalog needs no `tddy-build` dependency. Intentionally mirrors `tddy_build`'s
/// `TargetCapabilities` field-for-field; the provider maps across the crate boundary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogCapabilities {
    pub compile: bool,
    pub test: bool,
    pub run: bool,
    pub debug: bool,
}

/// A build target handed across the [`BuildCatalogProvider`] port.
///
/// Deliberately free of `tddy-build` types so the catalog keeps no dependency on it. Carries the rich
/// projection the BSP layer needs; primitive fields only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildTargetCatalogEntry {
    /// Build target id, e.g. `packages/foo:binary`.
    pub id: String,
    /// Build target `name`.
    pub name: String,
    /// Projected package (id prefix before `:`).
    pub package: String,
    /// `config.type` tag, e.g. `rust_library`.
    pub target_type: Option<String>,
    /// Directory of the `BUILD.yaml`, relative to the repo root.
    pub base_dir: Option<String>,
    /// Resolved tags (declared or derived).
    pub tags: Vec<String>,
    /// Resolved language ids (declared or derived).
    pub languages: Vec<String>,
    /// The target's declared `deps`.
    pub deps: Vec<String>,
    /// Source globs (union of the lowered actions' input globs).
    pub sources: Vec<String>,
    /// Declared output paths (union of the lowered actions' outputs).
    pub outputs: Vec<String>,
    /// Resolved lifecycle capabilities.
    pub capabilities: CatalogCapabilities,
    /// Absolute path of the `BUILD.yaml` this target came from.
    pub source_path: String,
}

/// The rich per-build-target read shape served to the BSP layer (unlike the collapsed
/// `ActionSummary`, this preserves capabilities/tags/languages/deps/sources/outputs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildTargetSummary {
    pub id: String,
    pub name: String,
    pub package: String,
    pub base_dir: Option<String>,
    pub target_type: Option<String>,
    pub tags: Vec<String>,
    pub languages: Vec<String>,
    pub deps: Vec<String>,
    pub sources: Vec<String>,
    pub outputs: Vec<String>,
    pub capabilities: CatalogCapabilities,
    pub source_path: String,
}

/// Discovers the repository's `BUILD.yaml` build targets as catalog entries.
pub trait BuildCatalogProvider: Send + Sync {
    /// Discover build targets under `repo_root`. Errors are surfaced as a message string.
    fn discover(&self, repo_root: &Path) -> Result<Vec<BuildTargetCatalogEntry>, String>;
}

/// What [`SessionCatalogs::open_and_populate`] opens a session's catalog from, and on.
pub struct SessionCatalogSources<'a> {
    /// The filesystem the session directory is canonicalised on, to register the catalog.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The repository whose build targets are listed, when the session has one.
    pub repo_root: Option<&'a Path>,
    /// The tddy data dir the populate scan reads.
    pub tddy_data_dir: &'a Path,
    /// Where the populate task is spawned.
    pub tasks: &'a dyn tddy_task_api::api::Tasks,
    /// The session the catalog belongs to.
    pub session_id: &'a str,
    /// Discovers the action manifests.
    pub actions: Arc<dyn tddy_session_store_api::api::session_actions::ActionSummaryLister>,
}

/// Opens a session's catalog and starts the scan that fills it.
#[async_trait]
pub trait SessionCatalogs: Send + Sync {
    /// Open the catalog of `session_dir` and populate it from `sources`, returning its build
    /// targets to be listed. The error is the catalog's own, as text.
    async fn open_and_populate(
        &self,
        session_dir: &Path,
        sources: SessionCatalogSources<'_>,
    ) -> Result<Arc<dyn BuildTargetListing>, String>;

    /// Fill the catalog of `session_dir` from `sources` for later reads, without registering it in
    /// this process. Returns when the scan has ended; the error is a catalog that could not be
    /// opened, as text.
    async fn populate(
        &self,
        session_dir: &Path,
        sources: SessionCatalogSources<'_>,
    ) -> Result<(), String>;
}

/// The build targets of one opened session catalog.
#[async_trait]
pub trait BuildTargetListing: Send + Sync {
    /// Every build target, ascending by id. Waits for the populate scan to finish.
    async fn list_build_targets(&self) -> Result<Vec<BuildTargetSummary>, String>;
}
