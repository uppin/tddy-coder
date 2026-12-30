//! A Coder workspace's lifecycle: its state over REST ([`crate::coder_rest`]), start and stop as
//! kept `host`-labelled tasks running `coder start <owner>/<ws>` / `coder stop -y <owner>/<ws>`
//! through the injected [`LoggedProcesses`], with only `PATH`, `HOME`, `CODER_URL` and
//! `CODER_SESSION_TOKEN` in the child's environment.
//!
//! Status mapping ([`coder_power_of`]): `running` → Running; `stopped` → Stopped; `starting`, or
//! `pending` with transition `start` → Starting; `stopping`, or `pending` with `stop` → Stopping;
//! `failed` → Failed; anything else → Unknown (in Coder's word).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_remote_shell_api::api::{CoderCredentials, CoderWorkspaceRef};
use tddy_task_api::api::{
    LoggedProcess, LoggedProcesses, Retention, TaskLabels, TaskSpec, Tasks, LABEL_HOST,
};

use crate::coder_rest::{CoderRestError, CoderWorkspaceApi, CoderWorkspaceDetail};
use crate::coder_workspaces::{CoderCredentialError, CoderCredentialSource};
use crate::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostLifecycleKind,
    HostLifecycleState, HostPower, LifecycleOp, StartedTask, HOST_START_TASK_KIND,
    HOST_STOP_TASK_KIND,
};

/// The power state a Coder build `status` / `transition` pair reads as.
///
/// `pending` carries no direction on its own, so it reads through its transition; every other
/// status names its power outright.
pub fn coder_power_of(status: &str, transition: &str) -> HostPower {
    match status {
        "running" => HostPower::Running,
        "stopped" => HostPower::Stopped,
        "starting" => HostPower::Starting,
        "stopping" => HostPower::Stopping,
        "pending" => match transition {
            "start" => HostPower::Starting,
            "stop" => HostPower::Stopping,
            _ => HostPower::Unknown(status.to_string()),
        },
        "failed" => HostPower::Failed("the last build failed".to_string()),
        _ => HostPower::Unknown(status.to_string()),
    }
}

/// Now, as the `observed_unix_ms` a state answer carries.
fn observed_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// One Coder workspace host.
pub struct CoderHostLifecycle {
    host_id: String,
    workspace: CoderWorkspaceRef,
    credentials: CoderCredentials,
    api: Arc<dyn CoderWorkspaceApi>,
    coder_cli: PathBuf,
    /// Makes the task bodies that run `coder`.
    processes: Arc<dyn LoggedProcesses>,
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
        processes: Arc<dyn LoggedProcesses>,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            host_id: host_id.into(),
            workspace,
            credentials,
            api,
            coder_cli,
            processes,
            daemon_instance_id: daemon_instance_id.into(),
        }
    }

    /// Refuse `op` when the workspace is already where it would go, then run `coder` with `args`
    /// as a kept `host`-labelled task.
    async fn run_op(
        &self,
        tasks: &dyn Tasks,
        requested_by: &str,
        op: LifecycleOp,
        kind: &str,
        args: Vec<OsString>,
    ) -> Result<StartedTask, HostLifecycleError> {
        let current = self.state().await?;
        let refusal = match (op, &current.power) {
            (LifecycleOp::Start, HostPower::Running) => Some("the workspace is already running"),
            (LifecycleOp::Start, HostPower::Starting) => Some("the workspace is already starting"),
            (LifecycleOp::Stop, HostPower::Stopped) => Some("the workspace is already stopped"),
            (LifecycleOp::Stop, HostPower::Stopping) => Some("the workspace is already stopping"),
            _ => None,
        };
        if let Some(reason) = refusal {
            return Err(HostLifecycleError::NotApplicable {
                op,
                reason: reason.to_string(),
            });
        }
        let process = LoggedProcess {
            program: self.coder_cli.clone(),
            args,
            env_clear: true,
            env: self.child_env(),
            cwd: None,
        };
        let spec = TaskSpec {
            kind: kind.to_string(),
            session_id: requested_by.to_string(),
            labels: TaskLabels(BTreeMap::from([(
                LABEL_HOST.to_string(),
                self.host_id.clone(),
            )])),
            retention: Retention::Kept,
            channels: vec![],
            with_log: true,
        };
        let handle = tasks
            .spawn_with(self.processes.body_of(process), spec)
            .await;
        Ok(StartedTask {
            task_id: handle.id.clone(),
            daemon_instance_id: self.daemon_instance_id.clone(),
        })
    }

    /// The workspace as the deployment currently reports it, with the same error mapping every
    /// lifecycle answer has gone through.
    async fn detail(&self) -> Result<CoderWorkspaceDetail, HostLifecycleError> {
        self.api
            .workspace(
                &self.credentials,
                &self.workspace.owner,
                &self.workspace.name,
            )
            .await
            .map_err(|error| rest_error_of(&self.host_id, error))
    }

    /// The workspace as Coder reports it now, refused as not applicable when it is not running.
    async fn a_running_workspace(
        &self,
        op: LifecycleOp,
    ) -> Result<CoderWorkspaceDetail, HostLifecycleError> {
        let detail = self.detail().await?;
        if coder_power_of(&detail.build_status, &detail.build_transition) != HostPower::Running {
            return Err(HostLifecycleError::NotApplicable {
                op,
                reason: "the workspace is not running".to_string(),
            });
        }
        Ok(detail)
    }

    /// The child's whole environment: the caller's `PATH` and `HOME` plus the deployment and
    /// token — never the daemon's own environment.
    fn child_env(&self) -> Vec<(OsString, OsString)> {
        let mut env: Vec<(OsString, OsString)> = Vec::new();
        for key in ["PATH", "HOME"] {
            if let Some(value) = std::env::var_os(key) {
                env.push((OsString::from(key), value));
            }
        }
        env.push((
            OsString::from("CODER_URL"),
            OsString::from(&self.credentials.url),
        ));
        env.push((
            OsString::from("CODER_SESSION_TOKEN"),
            OsString::from(self.credentials.token.expose()),
        ));
        env
    }
}

#[async_trait]
impl HostLifecycle for CoderHostLifecycle {
    fn host_id(&self) -> &str {
        &self.host_id
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        HostLifecycleCapabilities::ALL_OPS
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        let detail = self.detail().await?;
        let power = coder_power_of(&detail.build_status, &detail.build_transition);
        // The build deadline is only a shutdown time while the workspace is up; a stopped build
        // keeps its last deadline around, which is not a shutdown to come.
        let shutdown_at_unix_ms = match power {
            HostPower::Running => detail.deadline_unix_ms.filter(|ms| *ms > 0),
            _ => None,
        };
        Ok(HostLifecycleState {
            host_id: self.host_id.clone(),
            power,
            shutdown_at_unix_ms,
            capabilities: self.capabilities(),
            observed_unix_ms: observed_unix_ms(),
        })
    }

    async fn start(
        &self,
        tasks: &dyn Tasks,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        self.run_op(
            tasks,
            requested_by,
            LifecycleOp::Start,
            HOST_START_TASK_KIND,
            vec![
                OsString::from("start"),
                OsString::from(format!("{}/{}", self.workspace.owner, self.workspace.name)),
            ],
        )
        .await
    }

    async fn stop(
        &self,
        tasks: &dyn Tasks,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        self.run_op(
            tasks,
            requested_by,
            LifecycleOp::Stop,
            HOST_STOP_TASK_KIND,
            vec![
                OsString::from("stop"),
                OsString::from("-y"),
                OsString::from(format!("{}/{}", self.workspace.owner, self.workspace.name)),
            ],
        )
        .await
    }

    async fn set_shutdown(
        &self,
        at_unix_ms: u64,
    ) -> Result<HostLifecycleState, HostLifecycleError> {
        let detail = self.a_running_workspace(LifecycleOp::SetShutdown).await?;
        if at_unix_ms <= observed_unix_ms() {
            return Err(HostLifecycleError::NotApplicable {
                op: LifecycleOp::SetShutdown,
                reason: "the time is in the past".to_string(),
            });
        }
        if detail.ttl_ms.is_none() {
            // Auto-stop is off, and Coder refuses an `/extend` on a manual-shutdown workspace:
            // turn it on first, with the distance to `at` as the ttl.
            let ttl_ms = at_unix_ms.saturating_sub(observed_unix_ms());
            self.api
                .put_ttl(&self.credentials, &detail.id, Some(ttl_ms))
                .await
                .map_err(|error| rest_error_of(&self.host_id, error))?;
        }
        // Whether a future `at` is a time this deployment accepts is Coder's judgement, not this
        // provider's: a deadline it will not honour (one beyond the template's max, say) is
        // refused in Coder's own words, and the answer below is what Coder reports either way.
        self.api
            .put_extend(&self.credentials, &detail.id, at_unix_ms)
            .await
            .map_err(|error| rest_error_of(&self.host_id, error))?;
        self.state().await
    }

    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        let detail = self
            .a_running_workspace(LifecycleOp::ExtendShutdown)
            .await?;
        // A stopped build keeps its last deadline around, but a running one without a deadline
        // has nothing to extend.
        let deadline = detail
            .deadline_unix_ms
            .filter(|ms| *ms > 0)
            .ok_or_else(|| HostLifecycleError::NotApplicable {
                op: LifecycleOp::ExtendShutdown,
                reason: "the workspace has no scheduled shutdown to extend".to_string(),
            })?;
        if by_ms > MAX_EXTEND_BY_MS {
            return Err(HostLifecycleError::NotApplicable {
                op: LifecycleOp::ExtendShutdown,
                reason: format!(
                    "the extension is more than the {} hours a shutdown can be extended by",
                    MAX_EXTEND_BY_MS / HOUR_MS
                ),
            });
        }
        self.api
            .put_extend(&self.credentials, &detail.id, deadline + by_ms)
            .await
            .map_err(|error| rest_error_of(&self.host_id, error))?;
        self.state().await
    }

    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        let detail = self
            .a_running_workspace(LifecycleOp::CancelShutdown)
            .await?;
        self.api
            .put_ttl(&self.credentials, &detail.id, None)
            .await
            .map_err(|error| rest_error_of(&self.host_id, error))?;
        self.state().await
    }
}

/// A Coder REST error as the lifecycle error it answers as — the same mapping [`CoderHostLifecycle::state`]
/// has always read a workspace through.
fn rest_error_of(host_id: &str, error: CoderRestError) -> HostLifecycleError {
    match error {
        CoderRestError::Rejected(why) => HostLifecycleError::Rejected(why),
        CoderRestError::NotFound(_) => HostLifecycleError::UnknownHost(host_id.to_string()),
        CoderRestError::Unreachable(why) | CoderRestError::Unusable(why) => {
            HostLifecycleError::Unreachable(why)
        }
    }
}

const HOUR_MS: u64 = 60 * 60 * 1000;

/// The longest one `extend_shutdown` moves a deadline.
pub const MAX_EXTEND_BY_MS: u64 = 24 * HOUR_MS;

/// Resolves Coder host ids (`<parent>/coder/<account>/<owner>/<ws>`) to [`CoderHostLifecycle`]s
/// with the subject's credentials for that account.
pub struct CoderLifecycleKind {
    credentials: Arc<dyn CoderCredentialSource>,
    api: Arc<dyn CoderWorkspaceApi>,
    coder_cli: PathBuf,
    processes: Arc<dyn LoggedProcesses>,
    daemon_instance_id: String,
}

impl CoderLifecycleKind {
    pub fn new(
        credentials: Arc<dyn CoderCredentialSource>,
        api: Arc<dyn CoderWorkspaceApi>,
        coder_cli: PathBuf,
        processes: Arc<dyn LoggedProcesses>,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            credentials,
            api,
            coder_cli,
            processes,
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
        // `<parent>/coder/<account>/<owner>/<ws>`; anything else is not a Coder host.
        let parts: Vec<&str> = host_id.split('/').collect();
        let is_coder = parts.len() == 5
            && parts[1] == "coder"
            && !parts[2].is_empty()
            && !parts[3].is_empty()
            && !parts[4].is_empty();
        if !is_coder {
            return Err(HostLifecycleError::UnknownHost(host_id.to_string()));
        }
        let (account, owner, name) = (parts[2], parts[3], parts[4]);
        // A missing account reads as an unknown host: there is no workspace to act on without it.
        let credentials = self
            .credentials
            .credentials_for(subject, account)
            .map_err(|error| match error {
                CoderCredentialError::NoSuchAccount(_) => {
                    HostLifecycleError::UnknownHost(host_id.to_string())
                }
                _ => HostLifecycleError::Rejected(error.to_string()),
            })?;
        Ok(Arc::new(CoderHostLifecycle::new(
            host_id,
            CoderWorkspaceRef {
                owner: owner.to_string(),
                name: name.to_string(),
                agent: None,
            },
            credentials,
            Arc::clone(&self.api),
            self.coder_cli.clone(),
            Arc::clone(&self.processes),
            self.daemon_instance_id.clone(),
        )))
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
