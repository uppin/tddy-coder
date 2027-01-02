//! The session files of a [`DaemonSessionHost`]: installed by the composition root, asked for
//! attachments, context documents, context directories, host documents, session files and the
//! session-files service.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_rpc::Status;
use tddy_sandbox_api::api::ContextTree;
use tddy_service_interface::proto::session::SessionAttachment;
use tddy_session_files_api::api::attachment_progress::AttachmentMaterialization;
use tddy_session_files_api::api::context_docs::SessionContextDocs;
use tddy_session_files_api::api::context_sync::{ContextDirs, ContextSource};
use tddy_session_files_api::api::host_documents::{
    HostDocumentAddress, HostDocumentRoots, HostDocuments, ResolvedHostDocument,
};
use tddy_session_files_api::api::host_session_files::{HostSessionFilesSource, LaunchFilesHost};
use tddy_session_files_api::api::launch_session_files::LaunchSessionFiles;
use tddy_session_files_api::api::service::{LocalSessionFiles, SessionFilesPorts};
use tddy_session_files_api::api::session_files::{
    SessionFile, SessionFileError, SessionFileStores,
};

use super::DaemonSessionHost;

/// The refusal of everything a host with no session files is asked for.
const NOT_INSTALLED: &str = "no session files are installed on this host";

impl DaemonSessionHost {
    /// Install the host's session files (builder): what materializes a start's attachments, lists a
    /// session's context documents, syncs context directories, resolves host documents and serves
    /// `session_files.SessionFilesService`. Without it each of those is refused with
    /// `FAILED_PRECONDITION`; a start with no attachment needs none of them for its attachments.
    #[must_use]
    pub fn with_session_files(mut self, source: Arc<dyn HostSessionFilesSource>) -> Self {
        self.debug_assert_rpc_families_not_installed("with_session_files");
        self.ports.session_files = source;
        self
    }
}

fn not_installed() -> Status {
    Status::failed_precondition(NOT_INSTALLED)
}

/// The session files of a host that was handed none.
pub(crate) struct NoSessionFiles;

impl HostSessionFilesSource for NoSessionFiles {
    fn launch_files(&self, _host: LaunchFilesHost) -> Arc<dyn LaunchSessionFiles> {
        Arc::new(NoSessionFiles)
    }

    fn context_dirs(
        &self,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        _tree: Arc<dyn ContextTree>,
    ) -> Arc<dyn ContextDirs> {
        Arc::new(NoSessionFiles)
    }

    fn host_documents(&self, _fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn HostDocuments> {
        Arc::new(NoSessionFiles)
    }

    fn session_file_stores(
        &self,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Arc<dyn SessionFileStores> {
        Arc::new(NoSessionFiles)
    }

    fn service(&self, _ports: SessionFilesPorts) -> Result<Arc<LocalSessionFiles>, Status> {
        Err(not_installed())
    }
}

#[async_trait::async_trait]
impl LaunchSessionFiles for NoSessionFiles {
    async fn prepare_session_attachments(
        &self,
        ctx: &AttachmentMaterialization<'_>,
    ) -> Result<Vec<SessionAttachment>, Status> {
        // A request with no attachment has nothing to materialize, so it needs no session files.
        if ctx.attachments.is_empty() {
            return Ok(Vec::new());
        }
        Err(not_installed())
    }

    fn context_docs(
        &self,
        _git: GitProgram,
        _plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn SessionContextDocs>, Status> {
        Err(not_installed())
    }
}

impl ContextDirs for NoSessionFiles {
    fn populate(
        &self,
        _context_dir: &Path,
        _preamble: &str,
        _globs: &[String],
        _guidance_files: &[PathBuf],
        _source: &dyn ContextSource,
    ) -> Result<(), Status> {
        Err(not_installed())
    }
}

impl HostDocuments for NoSessionFiles {
    fn resolve(
        &self,
        _git: &GitProgram,
        _roots: HostDocumentRoots<'_>,
        _address: HostDocumentAddress<'_>,
    ) -> Result<ResolvedHostDocument, Status> {
        Err(not_installed())
    }

    fn delete_staged(
        &self,
        _os_user: &str,
        _staging_base_dir: &Path,
        _staging_id: &str,
        _file_name: &str,
    ) -> Result<(), Status> {
        Err(not_installed())
    }
}

impl SessionFileStores for NoSessionFiles {
    fn write(
        &self,
        _session_dir: &Path,
        name: &str,
        _content: &str,
    ) -> Result<SessionFile, SessionFileError> {
        Err(SessionFileError::Io {
            name: name.to_string(),
            message: NOT_INSTALLED.to_string(),
        })
    }

    fn list(&self, _session_dir: &Path) -> std::io::Result<Vec<SessionFile>> {
        Err(std::io::Error::other(NOT_INSTALLED))
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use tddy_rpc::{Code, Request};
    use tddy_service_interface::proto::session_files::ReadHostDocumentRequest;
    use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

    use super::*;

    fn a_materialization<'a>(
        attachments: &'a [SessionAttachment],
        progress: &'a AttachmentProgressSink,
    ) -> AttachmentMaterialization<'a> {
        AttachmentMaterialization {
            session_token: crate::test_util::TEST_TOKEN,
            os_user: crate::test_util::TEST_USER,
            sessions_base: Path::new("/nowhere"),
            session_id: "s1",
            attachments,
            progress,
        }
    }

    fn a_host_with_no_session_files() -> DaemonSessionHost {
        crate::test_util::test_host(
            tddy_fs_testing::disk_fs(),
            PathBuf::from("/nowhere"),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_files(Arc::new(NoSessionFiles))
    }

    #[tokio::test]
    async fn a_start_with_an_attachment_is_refused_by_name() {
        // Given
        let attachments = [SessionAttachment {
            basename: "notes.md".to_string(),
            ..Default::default()
        }];
        let progress = AttachmentProgressSink::discarding();

        // When
        let refusal = NoSessionFiles
            .prepare_session_attachments(&a_materialization(&attachments, &progress))
            .await
            .expect_err("an attachment needs session files");

        // Then
        assert_eq!(
            (refusal.code(), refusal.message.as_str()),
            (Code::FailedPrecondition, NOT_INSTALLED)
        );
    }

    #[tokio::test]
    async fn a_start_with_no_attachment_has_nothing_to_materialize() {
        // Given
        let progress = AttachmentProgressSink::discarding();

        // When
        let materialized = NoSessionFiles
            .prepare_session_attachments(&a_materialization(&[], &progress))
            .await
            .expect("there is nothing to do");

        // Then
        assert_eq!(materialized, Vec::new());
    }

    #[test]
    fn listing_a_sessions_files_is_refused_by_name() {
        // When
        let refusal = NoSessionFiles
            .list(Path::new("/nowhere"))
            .expect_err("a listing needs session files");

        // Then
        assert_eq!(refusal.to_string(), NOT_INSTALLED);
    }

    #[tokio::test]
    async fn reading_a_host_document_is_refused_by_name() {
        // Given
        let host = Arc::new(a_host_with_no_session_files());

        // When
        let refusal =
            tddy_service_interface::proto::session_files::SessionFilesService::read_host_document(
                &host.session_files_service(),
                Request::direct(ReadHostDocumentRequest {
                    session_token: crate::test_util::TEST_TOKEN.to_string(),
                    ..Default::default()
                }),
            )
            .await
            .expect_err("a document needs session files");

        // Then
        assert_eq!(
            (refusal.code(), refusal.message.as_str()),
            (Code::FailedPrecondition, NOT_INSTALLED)
        );
    }
}
