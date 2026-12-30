//! The host's [`HostDocuments`] and [`SessionFileStores`]: the crate's host-document and
//! session-file functions over the filesystem the wiring lends them.

use std::path::Path;
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_rpc::Status;

use crate::api::host_documents::{
    HostDocumentAddress, HostDocumentRoots, HostDocuments, ResolvedHostDocument,
};
use crate::api::session_files::{SessionFile, SessionFileError, SessionFileStores};
use crate::host_documents::resolve_host_document_on;
use crate::session_attachment_staging::{delete_staged_attachment_on, staging_root_for};
use crate::session_files::SessionFileStore;

/// This host's documents and session files, through its filesystem.
pub struct HostFiles {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl HostDocuments for HostFiles {
    fn resolve(
        &self,
        git: &GitProgram,
        roots: HostDocumentRoots<'_>,
        address: HostDocumentAddress<'_>,
    ) -> Result<ResolvedHostDocument, Status> {
        resolve_host_document_on(
            git,
            self.fs.as_ref(),
            roots,
            address.scope,
            address.session_id,
            address.project_id,
            address.relative_path,
        )
    }

    fn delete_staged(
        &self,
        os_user: &str,
        staging_base_dir: &Path,
        staging_id: &str,
        file_name: &str,
    ) -> Result<(), Status> {
        delete_staged_attachment_on(
            self.fs.as_ref(),
            &staging_root_for(os_user, staging_base_dir),
            staging_id,
            file_name,
        )
    }
}

impl SessionFileStores for HostFiles {
    fn write(
        &self,
        session_dir: &Path,
        name: &str,
        content: &str,
    ) -> Result<SessionFile, SessionFileError> {
        SessionFileStore::open(session_dir).write_on(self.fs.as_ref(), name, content)
    }

    fn list(&self, session_dir: &Path) -> std::io::Result<Vec<SessionFile>> {
        SessionFileStore::open(session_dir).list_on(self.fs.as_ref())
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    #[test]
    fn deleting_a_staged_upload_removes_the_file_and_its_completeness_marker() {
        // Given a finished upload staged under the user's root
        let staging = tempfile::tempdir().unwrap();
        let batch = staging_root_for("dev", staging.path()).join("batch-1");
        std::fs::create_dir_all(&batch).unwrap();
        let file = batch.join("notes.md");
        let marker = crate::session_attachment_staging::staged_complete_marker(&batch, "notes.md");
        std::fs::write(&file, "notes").unwrap();
        std::fs::write(&marker, "").unwrap();

        // When it is deleted
        HostFiles {
            fs: Arc::new(tddy_fs_testing::DiskFs),
        }
        .delete_staged("dev", staging.path(), "batch-1", "notes.md")
        .expect("the staged upload is deleted");

        // Then neither is left
        assert_eq!((file.exists(), marker.exists()), (false, false));
    }
}
