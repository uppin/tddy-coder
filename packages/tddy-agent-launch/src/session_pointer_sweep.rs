//! Startup sweep of dead-owner session pointers under `<tddy_data_dir>` (`#session-isolation` 2/5).
//!
//! Scans `<tddy_data_dir>/sessions/*/session.json`, `<tddy_data_dir>/sessions/*/context/session.json`,
//! and `<tddy_data_dir>/headless/*/session.json` (each named [`SESSION_POINTER_FILENAME`]) through
//! [`tddy_fs::Fs`], removing only pointers whose `owner` is on this host and dead. Never touches
//! git repositories or worktrees.

use std::io;
use std::path::{Path, PathBuf};

use tddy_core::session_pointer::{SessionPointer, SESSION_POINTER_FILENAME};
use tddy_fs::FsKind;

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
    fs: &dyn tddy_fs::Fs,
    tddy_data_dir: &Path,
) -> StalePointerSweepReport {
    let mut report = StalePointerSweepReport::default();
    sweep_bucket(fs, &tddy_data_dir.join("sessions"), true, &mut report);
    sweep_bucket(fs, &tddy_data_dir.join("headless"), false, &mut report);
    report
}

fn sweep_bucket(
    fs: &dyn tddy_fs::Fs,
    bucket_dir: &Path,
    include_split_context: bool,
    report: &mut StalePointerSweepReport,
) {
    let entries = match fs.read_dir(bucket_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(e) => {
            report
                .warnings
                .push(format!("could not read {}: {e}", bucket_dir.display()));
            return;
        }
    };

    for entry in entries {
        match fs.metadata(&entry) {
            Ok(meta) if meta.kind == FsKind::Dir => {}
            Ok(_) => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => {
                report
                    .warnings
                    .push(format!("could not stat {}: {e}", entry.display()));
                continue;
            }
        }
        inspect_pointer(fs, entry.join(SESSION_POINTER_FILENAME), report);
        if include_split_context {
            inspect_pointer(
                fs,
                entry.join("context").join(SESSION_POINTER_FILENAME),
                report,
            );
        }
    }
}

fn inspect_pointer(fs: &dyn tddy_fs::Fs, path: PathBuf, report: &mut StalePointerSweepReport) {
    let bytes = match fs.read(&path) {
        Ok(bytes) => bytes,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return;
        }
        Err(e) => {
            report
                .warnings
                .push(format!("could not read {}: {e}", path.display()));
            report.kept.push(path);
            return;
        }
    };

    let pointer: SessionPointer = match serde_json::from_slice(&bytes) {
        Ok(pointer) => pointer,
        Err(e) => {
            report
                .warnings
                .push(format!("could not parse {}: {e}", path.display()));
            report.kept.push(path);
            return;
        }
    };

    let is_dead_local_owner = pointer
        .owner
        .as_ref()
        .is_some_and(|owner| owner.is_on_this_host() && !owner.is_running());
    if !is_dead_local_owner {
        report.kept.push(path);
        return;
    }

    match fs.remove_file(&path) {
        Ok(()) => report.removed.push(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            report
                .warnings
                .push(format!("could not remove {}: {e}", path.display()));
            report.kept.push(path);
        }
    }
}
