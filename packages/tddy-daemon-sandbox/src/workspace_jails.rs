//! The workspace jails of this host behind one port: the registry that holds them and the
//! provisioner that builds them.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_sandbox_api::api::{
    WorkspaceJails, WorkspaceSandbox, WorkspaceSandboxProvisioner, WorkspaceSandboxSpec,
};
use tddy_rpc::Status;

use crate::sandbox_session::sandbox_error_to_status;
use crate::workspace_tool_sandbox::WorkspaceSandboxRegistry;

/// [`WorkspaceJails`] over the host's own registry and provisioner, so a jail built through this
/// port is the one tool dispatch finds.
pub struct HostWorkspaceJails {
    registry: Arc<WorkspaceSandboxRegistry>,
    provisioner: Arc<dyn WorkspaceSandboxProvisioner>,
}

impl HostWorkspaceJails {
    pub fn new(
        registry: Arc<WorkspaceSandboxRegistry>,
        provisioner: Arc<dyn WorkspaceSandboxProvisioner>,
    ) -> Self {
        Self {
            registry,
            provisioner,
        }
    }
}

#[async_trait]
impl WorkspaceJails for HostWorkspaceJails {
    async fn provision(&self, spec: &WorkspaceSandboxSpec) -> Result<(), Status> {
        let jail = self
            .provisioner
            .provision(spec)
            .await
            .map_err(sandbox_error_to_status)?;
        self.registry.insert(spec.session_id.clone(), jail).await;
        Ok(())
    }

    async fn get(&self, session_id: &str) -> Option<Arc<dyn WorkspaceSandbox>> {
        self.registry.get(session_id).await
    }

    async fn remove(&self, session_id: &str) -> Option<Arc<dyn WorkspaceSandbox>> {
        self.registry.remove(session_id).await
    }
}
