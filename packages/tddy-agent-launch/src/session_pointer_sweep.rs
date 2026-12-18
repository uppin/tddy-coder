//! Startup sweep of dead-owner session pointers under `<tddy_data_dir>` (`#session-isolation` 2/5).
//!
//! Scans `<tddy_data_dir>/sessions/*/session.json`, `<tddy_data_dir>/sessions/*/context/session.json`,
//! and `<tddy_data_dir>/headless/*/session.json` (each named [`SESSION_POINTER_FILENAME`]) through
//! [`tddy_fs::Fs`], removing only pointers whose `owner` is on this host and dead. Never touches
//! git repositories or worktrees.

use std::path::{Path, PathBuf};

use tddy_core::session_pointer::SESSION_POINTER_FILENAME;

/// Outcome of sweeping dead-owner [`SESSION_POINTER_FILENAME`] files under `<tddy_data_dir>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StalePointerSweepReport {
    /// Pointer files removed because their local owner process is no longer running.
    pub removed: Vec<PathBuf>,
    /// Pointer files preserved (live local owner, remote-host owner, ownerless, or unparseable).
    pub kept: Vec<PathBuf>,
    /// Non-fatal warnings recorded for corrupt pointer files or per-entry I/O errors.
    pub warnings: Vec<String>,
}

/// Sweep dead-owner [`SESSION_POINTER_FILENAME`] pointers under `tddy_data_dir` on the real
/// filesystem.
pub fn sweep_stale_session_pointers(tddy_data_dir: &Path) -> StalePointerSweepReport {
    sweep_stale_session_pointers_on(&tddy_fs::DiskFs, tddy_data_dir)
}

/// [`sweep_stale_session_pointers`] through the filesystem port.
pub fn sweep_stale_session_pointers_on(
    _fs: &dyn tddy_fs::Fs,
    _tddy_data_dir: &Path,
) -> StalePointerSweepReport {
    let _filename = SESSION_POINTER_FILENAME;
    // TODO(n2): implement
    StalePointerSweepReport::default()
}
