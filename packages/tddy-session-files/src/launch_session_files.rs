//! The host's [`LaunchSessionFiles`]: attachment materialization, the context-doc listing and the
//! context allow-list, over state the host lends it.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_git_exec_contract::{GitProgram, GitResolver};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::SessionAttachment;
use tddy_workflow_recipes_api::api::artifact_manifest::SessionArtifactManifests;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

use crate::api::attachment_progress::AttachmentMaterialization;
use crate::api::attachment_prompt::AttachmentHome;
use crate::api::context_docs::SessionContextDocs;
use crate::api::launch_session_files::LaunchSessionFiles;
use crate::session_context_docs::SessionContextDocsOn;
use crate::svc_materialize_staged_attachment::AttachmentState;

/// The owned form of [`AttachmentState`], handed to a launch as its session-files port.
pub struct HostSessionFiles {
    pub config: tddy_daemon_kernel_config::DaemonConfig,
    pub tddy_data_dir: PathBuf,
    pub staging_base_dir: PathBuf,
    pub peer_routing: tddy_host_service_api::api::peer_routing::PeerRouting,
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub git: GitResolver,
    pub projects: Arc<dyn tddy_projects_api::api::ProjectStore>,
    /// Finds each session's recipe manifest, as the program's wiring installed it. `None` refuses
    /// the context-doc listing.
    pub manifests: Option<Arc<dyn SessionArtifactManifests>>,
    /// The git-gated reads of a session's worktree, injected by the wiring. `None` refuses, by
    /// name, an attachment read out of one.
    pub worktree_files: Option<Arc<dyn WorktreeFiles>>,
}

#[async_trait::async_trait]
impl LaunchSessionFiles for HostSessionFiles {
    async fn prepare_session_attachments(
        &self,
        ctx: &AttachmentMaterialization<'_>,
    ) -> Result<Vec<SessionAttachment>, Status> {
        AttachmentState {
            config: &self.config,
            tddy_data_dir: &self.tddy_data_dir,
            staging_base_dir: &self.staging_base_dir,
            peer_routing: &self.peer_routing,
            fs: &*self.fs,
            git: &self.git,
            projects: &*self.projects,
            worktree_files: self.worktree_files.as_deref(),
        }
        .prepare_session_attachments(ctx)
        .await
    }

    fn context_docs(
        &self,
        git: GitProgram,
        plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn SessionContextDocs>, Status> {
        let manifests = self.manifests.clone().ok_or_else(|| {
            Status::failed_precondition("no session artifact manifests are installed on this host")
        })?;
        Ok(Arc::new(SessionContextDocsOn::new(
            manifests, git, plumbing, fs,
        )))
    }

    fn context_globs(&self, spec_globs: Option<&[String]>) -> Vec<String> {
        crate::context_files::context_globs(spec_globs)
    }

    fn prompt_with_attached_changeset(
        &self,
        initial_prompt: &str,
        materialized: &[SessionAttachment],
    ) -> String {
        crate::stack_doc_attachments::prompt_with_attached_changeset(initial_prompt, materialized)
    }

    fn attachments_prompt_line(
        &self,
        materialized: &[SessionAttachment],
        home: AttachmentHome<'_>,
    ) -> Option<String> {
        crate::attachment_prompt::attachments_prompt_line(materialized, home)
    }
}
