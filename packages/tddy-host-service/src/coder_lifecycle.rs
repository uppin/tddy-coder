//! A Coder workspace's lifecycle: its state over REST ([`crate::coder_rest`]), start and stop as
//! kept `host`-labelled tasks running `coder start <owner>/<ws>` / `coder stop -y <owner>/<ws>`
//! through `tddy_task::LoggedProcess`, with only `PATH`, `HOME`, `CODER_URL` and
//! `CODER_SESSION_TOKEN` in the child's environment.
//!
//! Status mapping ([`coder_power_of`]): `running` → Running; `stopped` → Stopped; `starting`, or
//! `pending` with transition `start` → Starting; `stopping`, or `pending` with `stop` → Stopping;
//! `failed` → Failed; anything else → Unknown (in Coder's word).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell::{CoderCredentials, CoderWorkspaceRef};
use tddy_task::TaskRegistry;

use crate::coder_rest::CoderWorkspaceApi;
use crate::coder_workspaces::CoderCredentialSource;
use crate::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostLifecycleKind,
    HostLifecycleState, HostPower, StartedTask,
};

/// The power state a Coder build `status` / `transition` pair reads as.
pub fn coder_power_of(status: &str, transition: &str) -> HostPower {
    let _ = (status, transition);
    todo!("TODO(coder-lifecycle): implement")
}

/// One Coder workspace host.
pub struct CoderHostLifecycle {
    host_id: String,
    workspace: CoderWorkspaceRef,
    credentials: CoderCredentials,
    api: Arc<dyn CoderWorkspaceApi>,
    coder_cli: PathBuf,
    /// The daemon whose registry holds the start/stop tasks (this one).
    daemon_instance_id: String,
}

impl CoderHostLifecycle {
    pub fn new(
        host_id: impl Into<String>,
        workspace: CoderWorkspaceRef,
        credentials: CoderCredentials,
        api: Arc<dyn CoderWorkspaceApi>,
        coder_cli: PathBuf,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            host_id: host_id.into(),
            workspace,
            credentials,
            api,
            coder_cli,
            daemon_instance_id: daemon_instance_id.into(),
        }
    }
}

#[async_trait]
impl HostLifecycle for CoderHostLifecycle {
    fn host_id(&self) -> &str {
        &self.host_id
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        todo!("TODO(coder-lifecycle): implement")
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = (&self.workspace, &self.credentials, &self.api);
        todo!("TODO(coder-lifecycle): implement")
    }

    async fn start(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let _ = (
            tasks,
            requested_by,
            &self.coder_cli,
            &self.daemon_instance_id,
        );
        todo!("TODO(coder-lifecycle): implement")
    }

    async fn stop(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let _ = (tasks, requested_by);
        todo!("TODO(coder-lifecycle): implement")
    }

    async fn set_shutdown(
        &self,
        at_unix_ms: u64,
    ) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = at_unix_ms;
        todo!("TODO(coder-schedule): implement")
    }

    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = by_ms;
        todo!("TODO(coder-schedule): implement")
    }

    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        todo!("TODO(coder-schedule): implement")
    }
}

/// The longest one `extend_shutdown` moves a deadline.
pub const MAX_EXTEND_BY_MS: u64 = 24 * 60 * 60 * 1000;

/// Resolves Coder host ids (`<parent>/coder/<account>/<owner>/<ws>`) to [`CoderHostLifecycle`]s
/// with the subject's credentials for that account.
pub struct CoderLifecycleKind {
    credentials: Arc<dyn CoderCredentialSource>,
    api: Arc<dyn CoderWorkspaceApi>,
    coder_cli: PathBuf,
    daemon_instance_id: String,
}

impl CoderLifecycleKind {
    pub fn new(
        credentials: Arc<dyn CoderCredentialSource>,
        api: Arc<dyn CoderWorkspaceApi>,
        coder_cli: PathBuf,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            credentials,
            api,
            coder_cli,
            daemon_instance_id: daemon_instance_id.into(),
        }
    }
}

#[async_trait]
impl HostLifecycleKind for CoderLifecycleKind {
    async fn resolve(
        &self,
        subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        let _ = (
            subject,
            host_id,
            &self.credentials,
            &self.api,
            &self.coder_cli,
            &self.daemon_instance_id,
        );
        todo!("TODO(coder-lifecycle): implement")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coder_build_status_and_transition_pairs_map_to_power_states() {
        // Given — each pair Coder reports, and the power state it reads as
        let table = [
            ("running", "start", HostPower::Running),
            ("stopped", "stop", HostPower::Stopped),
            ("starting", "start", HostPower::Starting),
            ("pending", "start", HostPower::Starting),
            ("stopping", "stop", HostPower::Stopping),
            ("pending", "stop", HostPower::Stopping),
            (
                "failed",
                "start",
                HostPower::Failed("the last build failed".to_string()),
            ),
            (
                "deleting",
                "delete",
                HostPower::Unknown("deleting".to_string()),
            ),
        ];

        for (status, transition, expected) in table {
            // When
            let power = coder_power_of(status, transition);

            // Then
            assert_eq!(power, expected, "{status}/{transition}");
        }
    }
}
