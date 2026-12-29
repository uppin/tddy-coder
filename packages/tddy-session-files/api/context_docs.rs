//! A session's context documents, as values and as a port: the recipe manifest's planning
//! docs and the documents an operator attached, listed for the session's row and for a child
//! session's start prompt.

use std::path::{Path, PathBuf};

/// Whether a context doc is recipe-owned (from the session's recipe manifest) or user-attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextDocKind {
    Manifest,
    Attachment,
}

/// Human description carried by every attachment row (attachments have no recipe-authored copy).
pub const ATTACHMENT_DOC_DESCRIPTION: &str = "Attached document";

/// One planning document for a session: its `key` (manifest key for a manifest doc, basename for an
/// attachment), on-disk `basename`, absolute `path` (not canonicalized — a manifest doc's file may
/// not exist), its `relative_path` under the artifacts root, a human `description`, whether it
/// currently `exists` on disk, its `kind`, and its on-disk size in bytes (`0` when it does not
/// exist).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextDoc {
    pub key: String,
    pub basename: String,
    pub path: PathBuf,
    /// Address under the artifacts root, POSIX-separated: a stack-level artifact's own basename,
    /// `attachments/<basename>` for an attachment, `prs/<node_id>/<basename>` for a per-PR
    /// document. This is what a `HostDocumentRef` under `SESSION_ARTIFACT` carries, and it is the
    /// server's to state — a client cannot tell a nested document from a flat one.
    pub relative_path: String,
    pub description: String,
    pub exists: bool,
    pub kind: ContextDocKind,
    pub size_bytes: u64,
}

/// The context documents of a session, listed through a port so a caller that only renders
/// the list names no listing implementation.
pub trait SessionContextDocs: Send + Sync {
    /// Enumerate `session_dir`'s context docs for the session's `recipe_name`: the recipe
    /// manifest's artifacts, then its per-PR documents, then its attachments. The manifest
    /// half is empty for a blank or unknown recipe; attachments are listed either way.
    fn context_docs_for_session(&self, recipe_name: &str, session_dir: &Path) -> Vec<ContextDoc>;
}
