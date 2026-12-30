//! Where an agent's context directory is synced from, and the port that fills one. The sync itself
//! stays in `tddy-session-files`.

use std::path::{Path, PathBuf};

use tddy_rpc::Status;
use tddy_sandbox_api::api::ContextManifest;

/// Where the agent's guidance is read from, for one session.
///
/// A trait rather than two syncers because the *decision* — what to fetch, what to delete, what to
/// leave alone — must be identical on both halves, and the only thing that differs is where the
/// bytes come from.
pub trait ContextSource: Send + Sync {
    /// Every allow-listed path the repository currently serves, with its hash.
    fn manifest(&self) -> Result<ContextManifest, Status>;

    /// The raw bytes of one allow-listed path. Never asked of a link entry: a link carries no
    /// bytes, and is recreated from the target its manifest entry names.
    fn read(&self, rel_path: &str) -> Result<Vec<u8>, Status>;
}

/// Fills a context directory from a source.
pub trait ContextDirs: Send + Sync {
    /// `ContextSyncer::populate`, over the filesystem and context tree the adapter holds.
    fn populate(
        &self,
        context_dir: &Path,
        preamble: &str,
        globs: &[String],
        guidance_files: &[PathBuf],
        source: &dyn ContextSource,
    ) -> Result<(), Status>;
}
