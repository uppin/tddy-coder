//! What reading a file out of a worktree shares: the values a listing and a read answer with, and
//! the path rules that start no process.

use std::path::{Component, Path, PathBuf};

use tddy_rpc::Status;

/// Maximum bytes returned by a single UTF-8 worktree read before the content is truncated.
pub const MAX_WORKTREE_FILE_BYTES: usize = 1024 * 1024; // 1 MiB

/// One entry in a single directory level of a worktree listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    /// Basename of the entry relative to its parent directory.
    pub name: String,
    pub is_dir: bool,
    /// On-disk size of a file entry, so a picker can refuse an oversized document before requesting
    /// it. A directory reports 0 — it has no attachable size and is never offered as a document. A
    /// path git still lists but the filesystem no longer holds (a tracked file deleted from the
    /// worktree) also reports 0: it has no bytes, and reading it fails for the same reason.
    pub size_bytes: u64,
}

/// Result of a size-capped UTF-8 file read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeFileContent {
    pub content_utf8: String,
    /// True when the file exceeded [`MAX_WORKTREE_FILE_BYTES`] and `content_utf8` was truncated.
    pub truncated: bool,
    /// Full on-disk size of the file in bytes, before any truncation.
    pub byte_size: u64,
}

/// Canonicalizes the worktree root, rejecting a missing/inaccessible directory.
///
/// Public because the context reader of `tddy-session-files` contains its reads against the very
/// same root with the very same rule; two spellings of "is this inside the worktree" is how one of
/// them ends up being the lenient one.
pub fn canonicalize_root_on(
    fs: &dyn tddy_fs_contract::Fs,
    worktree_root: &Path,
) -> Result<PathBuf, Status> {
    fs.canonicalize(worktree_root).map_err(|e| {
        log::debug!(
            "canonicalize_root: canonicalize {:?} failed: {}",
            worktree_root,
            e
        );
        Status::failed_precondition("worktree root is not accessible")
    })
}

/// The half of a worktree path check that reads only the string: absolute paths, leading separators
/// and `..` traversal are refused, and what comes back is the forward-slash spelling every caller
/// looks the path up as.
///
/// Apart from the containment check so the context reader can apply it *before* its allow-list gate.
/// That reader's refusals must not depend on the filesystem — a path outside the allow-list is
/// refused identically whether or not a file exists there — so it needs the syntactic guard on its
/// own, with containment applied after the gate rather than before it.
pub fn validate_rel_path_shape(rel_path: &str) -> Result<String, Status> {
    if rel_path.starts_with('/') || rel_path.starts_with('\\') {
        log::debug!(
            "validate_rel_path_shape: rejected leading separator: {:?}",
            rel_path
        );
        return Err(Status::invalid_argument("rel_path must be relative"));
    }
    // The traversal check reads the path with backslashes already taken as separators, the way
    // every use of it does. On Unix `..\secret.txt` is one legal filename rather than a
    // traversal, so checking the raw form here and the slashed form afterwards is how a request
    // gets refused for one reason while being looked up as something else entirely.
    let rel_slashed = rel_path.replace('\\', "/");
    let rel = Path::new(&rel_slashed);
    for comp in rel.components() {
        match comp {
            Component::ParentDir => {
                log::debug!(
                    "validate_rel_path_shape: rejected traversal segment: {:?}",
                    rel_path
                );
                return Err(Status::invalid_argument("rel_path must not contain '..'"));
            }
            Component::Prefix(_) | Component::RootDir => {
                log::debug!(
                    "validate_rel_path_shape: rejected absolute component: {:?}",
                    rel_path
                );
                return Err(Status::invalid_argument("rel_path must be relative"));
            }
            _ => {}
        }
    }

    Ok(rel_slashed.trim_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_path_comes_back_slashed_and_without_outer_separators() {
        // When
        let shaped = validate_rel_path_shape("src\\nested/");

        // Then
        assert_eq!(shaped.map_err(|s| s.message), Ok("src/nested".to_string()));
    }

    #[test]
    fn a_traversal_spelled_with_backslashes_is_refused() {
        // When
        let refusal = validate_rel_path_shape("..\\secret.txt");

        // Then
        assert_eq!(
            refusal.map_err(|s| s.message),
            Err("rel_path must not contain '..'".to_string())
        );
    }

    #[test]
    fn an_absolute_path_is_refused() {
        // When
        let refusal = validate_rel_path_shape("/etc");

        // Then
        assert_eq!(
            refusal.map_err(|s| s.message),
            Err("rel_path must be relative".to_string())
        );
    }

    #[test]
    fn a_worktree_root_that_is_not_there_is_refused() {
        // Given
        let dir = tempfile::tempdir().unwrap();

        // When
        let refusal = canonicalize_root_on(&tddy_fs_testing::DiskFs, &dir.path().join("gone"));

        // Then
        assert_eq!(
            refusal.map_err(|s| s.message),
            Err("worktree root is not accessible".to_string())
        );
    }
}
