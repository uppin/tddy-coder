//! Session files for the suites that list sessions through a host and pin no context document.

use std::path::Path;
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_rpc::Status;
use tddy_sandbox_api::api::ContextTree;
use tddy_service_interface::proto::session::SessionAttachment;
use tddy_session_files_api::api::attachment_progress::AttachmentMaterialization;
use tddy_session_files_api::api::context_docs::{ContextDoc, SessionContextDocs};
use tddy_session_files_api::api::context_sync::ContextDirs;
use tddy_session_files_api::api::host_documents::HostDocuments;
use tddy_session_files_api::api::host_session_files::{HostSessionFilesSource, LaunchFilesHost};
use tddy_session_files_api::api::launch_session_files::LaunchSessionFiles;
use tddy_session_files_api::api::service::{LocalSessionFiles, SessionFilesPorts};
use tddy_session_files_api::api::session_files::SessionFileStores;

use crate::connection_service::svc_session_files_wiring::NoSessionFiles;

/// Session files that answer a context-document listing with none, and refuse everything else as a
/// host with no session files does. The suites that list through a host pin no context document —
/// the real session files are `tddy-session-files`' — but a listing on a host with none fails.
pub struct NoContextDocuments;

impl HostSessionFilesSource for NoContextDocuments {
    fn launch_files(&self, _host: LaunchFilesHost) -> Arc<dyn LaunchSessionFiles> {
        Arc::new(NoContextDocuments)
    }

    fn context_dirs(
        &self,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        tree: Arc<dyn ContextTree>,
    ) -> Arc<dyn ContextDirs> {
        NoSessionFiles.context_dirs(fs, tree)
    }

    fn host_documents(&self, fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn HostDocuments> {
        NoSessionFiles.host_documents(fs)
    }

    fn session_file_stores(&self, fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn SessionFileStores> {
        NoSessionFiles.session_file_stores(fs)
    }

    fn service(&self, ports: SessionFilesPorts) -> Result<Arc<LocalSessionFiles>, Status> {
        NoSessionFiles.service(ports)
    }
}

#[async_trait::async_trait]
impl LaunchSessionFiles for NoContextDocuments {
    async fn prepare_session_attachments(
        &self,
        ctx: &AttachmentMaterialization<'_>,
    ) -> Result<Vec<SessionAttachment>, Status> {
        NoSessionFiles.prepare_session_attachments(ctx).await
    }

    fn context_docs(
        &self,
        _git: GitProgram,
        _plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn SessionContextDocs>, Status> {
        Ok(Arc::new(NoContextDocuments))
    }
}

impl SessionContextDocs for NoContextDocuments {
    fn context_docs_for_session(&self, _recipe_name: &str, _session_dir: &Path) -> Vec<ContextDoc> {
        Vec::new()
    }
}
