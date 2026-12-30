//! The port a session launch reads and writes session files through: materializing a request's
//! attachments, listing a session's context documents, and the context allow-list it syncs.
//!
//! Implemented in `tddy-session-files` (`launch_session_files::HostSessionFiles`) and injected
//! by the session host.

use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::SessionAttachment;

use crate::api::attachment_progress::AttachmentMaterialization;
use crate::api::context_docs::SessionContextDocs;

#[async_trait::async_trait]
pub trait LaunchSessionFiles: Send + Sync {
    /// Pre-creates the session directory when needed and materializes the request's attachments
    /// into it, before the agent is spawned.
    async fn prepare_session_attachments(
        &self,
        ctx: &AttachmentMaterialization<'_>,
    ) -> Result<Vec<SessionAttachment>, Status>;

    /// The listing of a session's context documents, over `git`, the `plumbing` the caller's
    /// wiring passes, and `fs`.
    fn context_docs(
        &self,
        git: GitProgram,
        plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Arc<dyn SessionContextDocs>;

    /// The context globs a session syncs, from the globs its agent's spec declares; `None` for a
    /// session with no agent.
    fn context_globs(&self, spec_globs: Option<&[String]>) -> Vec<String>;
}
