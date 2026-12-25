//! Resolve paths under `session_dir/artifacts/` for workflow session artifacts.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Default subdirectory for session-scoped workflow outputs (new sessions).
#[inline]
pub fn session_artifacts_root(session_dir: &Path) -> PathBuf {
    let root = session_dir.join("artifacts");
    log::debug!(
        "[tddy_workflow] session_artifacts_root session_dir={:?} -> {:?}",
        session_dir,
        root
    );
    root
}

/// Canonical path for a new write: `session_dir/artifacts/<basename>`.
#[inline]
pub fn canonical_artifact_write_path(session_dir: &Path, basename: &str) -> PathBuf {
    let p = session_artifacts_root(session_dir).join(basename);
    log::debug!(
        "[tddy_workflow] canonical_artifact_write_path basename={:?} -> {:?}",
        basename,
        p
    );
    p
}

/// Subdirectory of `artifacts/` holding user-attached documents.
pub const SESSION_ATTACHMENTS_SUBDIR: &str = "attachments";

/// Subdirectory of the artifacts root for user-attached documents: `session_dir/artifacts/attachments/`.
#[inline]
pub fn session_attachments_root(session_dir: &Path) -> PathBuf {
    let root = session_artifacts_root(session_dir).join(SESSION_ATTACHMENTS_SUBDIR);
    log::debug!(
        "[tddy_workflow] session_attachments_root session_dir={:?} -> {:?}",
        session_dir,
        root
    );
    root
}

/// Subdirectory of the session directory holding a work queue's items' files — beside
/// `work-queue.yaml`, not under `artifacts/`: item files are the queue's own bytes, not session
/// artifacts, and must not surface in `context_docs` scans.
pub const WORK_QUEUE_FILES_SUBDIR: &str = "work-queue-files";

/// Where a session's work queue stores its items' files:
/// `session_dir/work-queue-files/`.
#[inline]
pub fn work_queue_files_root(session_dir: &Path) -> PathBuf {
    session_dir.join(WORK_QUEUE_FILES_SUBDIR)
}

/// Canonical path for a new attachment write: `session_dir/artifacts/attachments/<basename>`.
#[inline]
pub fn canonical_attachment_write_path(session_dir: &Path, basename: &str) -> PathBuf {
    let p = session_attachments_root(session_dir).join(basename);
    log::debug!(
        "[tddy_workflow] canonical_attachment_write_path basename={:?} -> {:?}",
        basename,
        p
    );
    p
}

/// Ordered candidate paths for an existing file `basename`: prefers `artifacts/`, then legacy
/// `<sessions>/<uuid>/<basename>` when `session_dir` is nested under `.../sessions/<uuid>/...`,
/// then `session_dir/<basename>`. Pure path computation with no disk I/O.
pub fn session_artifact_candidates(session_dir: &Path, basename: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::with_capacity(3);
    candidates.push(session_artifacts_root(session_dir).join(basename));

    let mut current = session_dir.to_path_buf();
    while let Some(parent) = current.parent() {
        if parent.file_name() == Some(OsStr::new("sessions")) {
            let uuid_root = current.join(basename);
            if !candidates.contains(&uuid_root) {
                candidates.push(uuid_root);
            }
            break;
        }
        if parent == current {
            break;
        }
        current = parent.to_path_buf();
    }

    let flat = session_dir.join(basename);
    if !candidates.contains(&flat) {
        candidates.push(flat);
    }

    candidates
}

/// Message substituted when the artifact is missing or cannot be read as UTF-8.
pub const SESSION_ARTIFACT_READ_PLACEHOLDER: &str = "Could not read session artifact";

/// One attachment file on disk under `artifacts/attachments/`: its `basename`, absolute `path`, and
/// size in bytes as reported by the filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAttachmentFile {
    pub basename: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// Turns raw `(path, size_bytes)` directory entries into [`SessionAttachmentFile`] values, sorted
/// deterministically by basename. Entries without a filename are skipped. Pure computation with no
/// disk I/O.
pub fn session_attachments_from(
    entries: impl IntoIterator<Item = (PathBuf, u64)>,
) -> Vec<SessionAttachmentFile> {
    let mut files: Vec<SessionAttachmentFile> = entries
        .into_iter()
        .filter_map(|(path, size_bytes)| {
            let basename = path.file_name().map(|n| n.to_string_lossy().into_owned())?;
            Some(SessionAttachmentFile {
                basename,
                path,
                size_bytes,
            })
        })
        .collect();
    files.sort_by(|a, b| a.basename.cmp(&b.basename));
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_artifacts_root_appends_artifacts_segment() {
        // Given a session directory
        let dir = Path::new("/tmp/session");

        // When computing the artifacts root
        let root = session_artifacts_root(dir);

        // Then it is session_dir/artifacts/
        assert_eq!(
            root,
            dir.join("artifacts"),
            "session_artifacts_root must return session_dir/artifacts/"
        );
    }

    #[test]
    fn canonical_write_path_under_artifacts_subdir() {
        // Given a session directory
        let dir = Path::new("/tmp/session");

        // When computing the canonical write path for PRD.md
        let path = canonical_artifact_write_path(dir, "PRD.md");

        // Then it is session_dir/artifacts/PRD.md
        assert_eq!(
            path,
            dir.join("artifacts").join("PRD.md"),
            "canonical path must be session_dir/artifacts/<basename> for default layout"
        );
    }

    #[test]
    fn session_artifact_candidates_nested_under_sessions_uuid_orders_artifacts_uuid_then_flat() {
        // Given a session nested under sessions/<uuid>/2026-03-24-feature
        let uuid = Path::new("/tmp/sessions/a97addd3-c31b-442b-a6b0-a63abe99e11d");
        let nested = uuid.join("2026-03-24-feature");

        // When computing candidate paths for PRD.md
        let candidates = session_artifact_candidates(&nested, "PRD.md");

        // Then artifacts/ comes first, then legacy uuid root, then the nested session root
        assert_eq!(
            candidates,
            vec![
                nested.join("artifacts").join("PRD.md"),
                uuid.join("PRD.md"),
                nested.join("PRD.md"),
            ]
        );
    }

    #[test]
    fn session_artifact_candidates_at_sessions_uuid_omits_duplicate_flat_path() {
        // Given a session directory directly at sessions/<uuid>/
        let uuid = Path::new("/tmp/sessions/uuid-here");

        // When computing candidate paths for PRD.md
        let candidates = session_artifact_candidates(uuid, "PRD.md");

        // Then artifacts/ and uuid root are returned with no duplicate
        assert_eq!(
            candidates,
            vec![uuid.join("artifacts").join("PRD.md"), uuid.join("PRD.md")]
        );
    }

    #[test]
    fn session_artifact_candidates_without_sessions_segment_returns_artifacts_then_flat() {
        // Given a session directory with no sessions/ ancestor
        let root = Path::new("/tmp/flat-session");

        // When computing candidate paths for PRD.md
        let candidates = session_artifact_candidates(root, "PRD.md");

        // Then artifacts/ comes before the flat session root
        assert_eq!(
            candidates,
            vec![root.join("artifacts").join("PRD.md"), root.join("PRD.md")]
        );
    }

    // ---- attachments layout ---------------------------------------------------------------
    // `session_attachments_root` / `canonical_attachment_write_path` are defined by these tests;
    // see docs/ft/coder/session-attachments.md.

    #[test]
    fn session_attachments_root_is_the_attachments_subdir_of_the_artifacts_root() {
        // Given a session directory
        let dir = Path::new("/tmp/session");

        // When computing the attachments root
        let root = session_attachments_root(dir);

        // Then it sits inside artifacts/, so one artifact root covers recipe docs and attachments
        assert_eq!(
            root,
            session_artifacts_root(dir).join(SESSION_ATTACHMENTS_SUBDIR),
            "session_attachments_root must return session_dir/artifacts/attachments/"
        );
        assert_eq!(
            root,
            dir.join("artifacts").join("attachments"),
            "the attachments subdirectory is named 'attachments'"
        );
    }

    #[test]
    fn canonical_attachment_write_path_joins_the_basename_under_the_attachments_root() {
        // Given a session directory
        let dir = Path::new("/tmp/session");

        // When computing the write path for an attached document
        let path = canonical_attachment_write_path(dir, "requirements.pdf");

        // Then it is session_dir/artifacts/attachments/<basename>
        assert_eq!(
            path,
            dir.join("artifacts")
                .join("attachments")
                .join("requirements.pdf")
        );
    }

    #[test]
    fn session_attachments_from_extracts_basenames_sorts_deterministically_and_skips_nameless() {
        // Given unsorted entries including a root path with no filename
        let entries = vec![
            (PathBuf::from("/s/artifacts/attachments/zeta.md"), 5),
            (PathBuf::from("/"), 99),
            (PathBuf::from("/s/artifacts/attachments/alpha.md"), 3),
            (PathBuf::from("/s/artifacts/attachments/mid.png"), 4),
        ];

        // When converting into SessionAttachmentFile records
        let attachments = session_attachments_from(entries);

        // Then the nameless entry is skipped and the rest are sorted by basename with sizes kept
        assert_eq!(
            attachments,
            vec![
                SessionAttachmentFile {
                    basename: "alpha.md".to_string(),
                    path: PathBuf::from("/s/artifacts/attachments/alpha.md"),
                    size_bytes: 3,
                },
                SessionAttachmentFile {
                    basename: "mid.png".to_string(),
                    path: PathBuf::from("/s/artifacts/attachments/mid.png"),
                    size_bytes: 4,
                },
                SessionAttachmentFile {
                    basename: "zeta.md".to_string(),
                    path: PathBuf::from("/s/artifacts/attachments/zeta.md"),
                    size_bytes: 5,
                },
            ]
        );
    }
}
