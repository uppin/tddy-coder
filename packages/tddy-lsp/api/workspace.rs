//! What names one server, what a document opened on it holds, and where a workspace's root is.

use std::path::{Path, PathBuf};

use crate::api::allowlist::LanguageId;
use crate::api::error::LspError;

/// The stable reuse key: one server per workspace root + language.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LspKey {
    pub root: PathBuf,
    pub language: LanguageId,
}

/// A source file to open as an LSP document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSource {
    pub uri: String,
    pub language_id: String,
    pub text: String,
}

/// Resolve the workspace root for a target directory. Getting this stable is what makes two
/// targets in one workspace actually share a server.
///
/// The rule is `cargo locate-project --workspace`'s, bounded by the repository: walking outward
/// from `target_dir`, the nearest `Cargo.toml` that declares `[workspace]` is the root; failing
/// that, the nearest manifest, since a package in no workspace is its own root; failing that,
/// `target_dir` itself. The walk ends at the first directory holding `.git` — a directory for a
/// checkout, a file for a linked worktree — because a repository nested inside another (a worktree
/// under `<main>/.worktrees/`) is a separate tree, and rooting it at the enclosing checkout serves,
/// and edits, the wrong one.
///
/// Cargo itself does not stop at `.git`, and it honours `package.workspace` and `exclude`. Neither
/// changes the answer for a tree cargo accepts: a package below a `[workspace]` that does not list
/// it is an error to cargo unless it declares its own `[workspace]`, which this walk finds first.
///
/// # Errors
///
/// [`LspError::Io`] when a `Cargo.toml` on the walk cannot be read, since whether it declares a
/// workspace is the whole question.
///
/// `fs` is the filesystem port it goes through.
pub fn workspace_root_for_on(
    fs: &dyn tddy_fs_contract::Fs,
    target_dir: &Path,
) -> Result<PathBuf, LspError> {
    nearest_workspace_root(fs, target_dir, None)
}

/// [`workspace_root_for_on`], searching no further out than `bound`.
///
/// The walk stops at `bound` and examines it, so the root found is `bound` or lies beneath it. A
/// target outside `bound` is refused rather than searched for above it: a root above the tree the
/// caller named is the wrong tree.
///
/// # Errors
///
/// [`LspError::Io`] when `target_dir` is not beneath `bound`, or when a `Cargo.toml` on the walk
/// cannot be read.
///
/// `fs` is the filesystem port it goes through.
pub fn workspace_root_within_on(
    fs: &dyn tddy_fs_contract::Fs,
    target_dir: &Path,
    bound: &Path,
) -> Result<PathBuf, LspError> {
    if !target_dir.starts_with(bound) {
        return Err(LspError::Io(format!(
            "{} is outside {}, so no workspace root beneath {} holds it",
            target_dir.display(),
            bound.display(),
            bound.display()
        )));
    }
    nearest_workspace_root(fs, target_dir, Some(bound))
}

fn nearest_workspace_root(
    fs: &dyn tddy_fs_contract::Fs,
    target_dir: &Path,
    bound: Option<&Path>,
) -> Result<PathBuf, LspError> {
    let mut nearest_manifest = None;
    for ancestor in target_dir.ancestors() {
        let manifest = ancestor.join("Cargo.toml");
        if fs
            .metadata_follow(&manifest)
            .map(|m| m.kind == tddy_fs_contract::FsKind::File)
            .unwrap_or(false)
        {
            let text = fs
                .read_to_string(&manifest)
                .map_err(|err| LspError::Io(format!("{}: {err}", manifest.display())))?;
            if declares_workspace(&text) {
                return Ok(ancestor.to_path_buf());
            }
            nearest_manifest.get_or_insert_with(|| ancestor.to_path_buf());
        }
        if fs.exists(&ancestor.join(".git")) || Some(ancestor) == bound {
            break;
        }
    }
    Ok(nearest_manifest.unwrap_or_else(|| target_dir.to_path_buf()))
}

/// Whether a manifest opens a `[workspace]` table, or one of its `[workspace.*]` subtables — either
/// makes the directory holding it a workspace root.
fn declares_workspace(manifest: &str) -> bool {
    let without_comment = |line: &str| line.split('#').next().unwrap_or_default().trim().to_owned();
    manifest.lines().map(without_comment).any(|line| {
        line == "[workspace]"
            || line
                .strip_prefix("[workspace.")
                .is_some_and(|rest| rest.ends_with(']'))
    })
}
