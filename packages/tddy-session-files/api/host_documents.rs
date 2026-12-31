//! Documents already on a connected host: what names one, what a resolved one is, and the port
//! that resolves them and deletes staged uploads. The guards stay in `tddy-session-files`.

use std::path::{Path, PathBuf};

use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectStore;
use tddy_rpc::Status;
use tddy_service_interface::proto::types::HostDocumentScope;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

/// A host document resolved to a real file on disk: its canonical path and on-disk size, with
/// every scope, containment and completeness guard already applied. Split out from the byte read
/// so the streaming reader applies its own (larger) cap without duplicating a single guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedHostDocument {
    pub path: PathBuf,
    pub byte_size: u64,
}

/// Where a host document is looked for: whose home, and the daemon's data and staging directories.
#[derive(Clone, Copy)]
pub struct HostDocumentRoots<'a> {
    pub os_user: &'a str,
    pub tddy_data_dir: &'a Path,
    pub staging_base_dir: &'a Path,
    /// This host's project registry.
    pub projects: &'a dyn ProjectStore,
    /// The git-gated reads of a session's worktree. `None` refuses, by name, the
    /// `SESSION_WORKTREE` scope; no other scope asks for it.
    pub worktree_files: Option<&'a dyn WorktreeFiles>,
}

/// Which document is meant, within its roots.
#[derive(Clone, Copy)]
pub struct HostDocumentAddress<'a> {
    pub scope: HostDocumentScope,
    pub session_id: &'a str,
    pub project_id: &'a str,
    pub relative_path: &'a str,
}

/// This host's documents.
pub trait HostDocuments: Send + Sync {
    /// Resolve a document to its file, with every guard applied; no bytes are read.
    fn resolve(
        &self,
        git: &GitProgram,
        roots: HostDocumentRoots<'_>,
        address: HostDocumentAddress<'_>,
    ) -> Result<ResolvedHostDocument, Status>;

    /// Remove one staged upload of `os_user`'s.
    fn delete_staged(
        &self,
        os_user: &str,
        staging_base_dir: &Path,
        staging_id: &str,
        file_name: &str,
    ) -> Result<(), Status>;
}
