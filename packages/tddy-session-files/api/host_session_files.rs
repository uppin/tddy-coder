//! The port the session host takes its session files from: one source, so a program installs all
//! of them or none.
//!
//! Implemented in `tddy-session-files` (`host_session_files::SessionFilesOnHost`) and installed by
//! the program that builds the host.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel_config::DaemonConfig;
use tddy_git_exec_contract::GitResolver;
use tddy_host_service_api::api::peer_routing::PeerRouting;
use tddy_rpc::Status;
use tddy_sandbox_api::api::ContextTree;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

use crate::api::context_sync::ContextDirs;
use crate::api::host_documents::HostDocuments;
use crate::api::launch_session_files::LaunchSessionFiles;
use crate::api::service::{LocalSessionFiles, SessionFilesPorts};
use crate::api::session_files::SessionFileStores;

/// What a host lends the session files a launch reads and writes through.
pub struct LaunchFilesHost {
    pub config: DaemonConfig,
    pub tddy_data_dir: PathBuf,
    pub staging_base_dir: PathBuf,
    pub peer_routing: PeerRouting,
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub git: GitResolver,
    pub projects: Arc<dyn tddy_projects_api::api::ProjectStore>,
    /// The git-gated reads of a session's worktree, injected by the wiring. `None` refuses, by
    /// name, an attachment read out of one.
    pub worktree_files: Option<Arc<dyn WorktreeFiles>>,
}

/// Makes the session files of one host, over what the host lends it.
pub trait HostSessionFilesSource: Send + Sync {
    /// What a launch materializes attachments and lists context documents through.
    fn launch_files(&self, host: LaunchFilesHost) -> Arc<dyn LaunchSessionFiles>;

    /// The context directories a split agent's guidance is synced into.
    fn context_dirs(
        &self,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        tree: Arc<dyn ContextTree>,
    ) -> Arc<dyn ContextDirs>;

    /// The host's documents, resolved and deleted over `fs`.
    fn host_documents(&self, fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn HostDocuments>;

    /// The session files of the host's sessions, over `fs`.
    fn session_file_stores(&self, fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<dyn SessionFileStores>;

    /// The `session_files.SessionFilesService` of the host.
    ///
    /// `FAILED_PRECONDITION` when no session files are installed.
    fn service(&self, ports: SessionFilesPorts) -> Result<Arc<LocalSessionFiles>, Status>;
}
