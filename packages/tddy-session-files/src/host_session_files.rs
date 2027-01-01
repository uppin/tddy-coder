//! This host's [`HostSessionFilesSource`]: every session file a session host reads and writes, made
//! over what the host lends.

use std::sync::Arc;

use tddy_rpc::Status;
use tddy_sandbox_api::api::ContextTree;
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifests;

use crate::api::context_sync::ContextDirs;
use crate::api::host_documents::HostDocuments;
use crate::api::host_session_files::{HostSessionFilesSource, LaunchFilesHost};
use crate::api::launch_session_files::LaunchSessionFiles;
use crate::api::service::{LocalSessionFiles, SessionFilesPorts};
use crate::api::session_files::SessionFileStores;
use crate::context_sync::HostContextDirs;
use crate::host_files::HostFiles;
use crate::launch_session_files::HostSessionFiles;
use crate::service::SessionFilesServiceImpl;

/// This host's session files. `manifests` finds each session's recipe manifest.
pub struct SessionFilesOnHost {
    pub manifests: Arc<dyn SessionArtifactManifests>,
}

impl HostSessionFilesSource for SessionFilesOnHost {
    fn launch_files(&self, host: LaunchFilesHost) -> Arc<dyn LaunchSessionFiles> {
        Arc::new(HostSessionFiles {
            config: host.config,
            tddy_data_dir: host.tddy_data_dir,
            staging_base_dir: host.staging_base_dir,
            peer_routing: host.peer_routing,
            fs: host.fs,
            git: host.git,
            projects: host.projects,
            manifests: Arc::clone(&self.manifests),
            worktree_files: host.worktree_files,
        })
    }

    fn context_dirs(
        &self,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        tree: Arc<dyn ContextTree>,
    ) -> Arc<dyn ContextDirs> {
        Arc::new(HostContextDirs { fs, tree })
    }

    fn host_documents(&self, fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn HostDocuments> {
        Arc::new(HostFiles { fs })
    }

    fn session_file_stores(&self, fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn SessionFileStores> {
        Arc::new(HostFiles { fs })
    }

    fn service(&self, ports: SessionFilesPorts) -> Result<Arc<LocalSessionFiles>, Status> {
        Ok(Arc::new(SessionFilesServiceImpl::new(ports)))
    }
}
