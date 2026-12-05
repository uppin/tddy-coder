//! Free disk per host kind: a daemon host through its `DaemonDiskSource` (local `df`, or
//! `GetHostDisk` of another daemon); an SSH / Coder / VM host by running `df -Pk "$HOME"` over its
//! remote shell under `PROBE_DEADLINE`. The probe's failure is the host's unreachable reason.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_remote_shell::ExecRequest;

use crate::model::{HostDisk, RosterHostKind};
use crate::ports::{DaemonDiskSource, DiskProbe, ShellForHost};

/// The disk probe the daemon wires.
pub struct RemoteShellDiskProbe {
    shells: Arc<dyn ShellForHost>,
    daemons: Arc<dyn DaemonDiskSource>,
}

impl RemoteShellDiskProbe {
    pub fn new(shells: Arc<dyn ShellForHost>, daemons: Arc<dyn DaemonDiskSource>) -> Self {
        Self { shells, daemons }
    }
}

#[async_trait]
impl DiskProbe for RemoteShellDiskProbe {
    async fn free_disk(
        &self,
        subject: &str,
        host_id: &str,
        kind: RosterHostKind,
    ) -> Result<HostDisk, String> {
        if kind == RosterHostKind::Daemon {
            return self.daemons.disk_of(host_id).await;
        }
        let shell = self.shells.shell_for(subject, host_id).await?;
        let output = shell
            .exec(ExecRequest::new("df -Pk \"$HOME\"").within(crate::PROBE_DEADLINE))
            .await
            .map_err(|err| err.to_string())?;
        if output.status != 0 {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let trimmed = stderr.trim();
            if trimmed.is_empty() {
                return Err(format!("df exited with status {}", output.status));
            }
            return Err(trimmed.to_string());
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let space = tddy_worktree_service::filesystem_space::parse_df_portable(&stdout)
            .ok_or_else(|| format!("df printed unreadable output: {}", stdout.trim()))?;
        Ok(HostDisk {
            free_bytes: space.free_bytes,
            total_bytes: space.total_bytes,
            low: tddy_worktree_service::filesystem_space::free_space_is_low(space.free_bytes),
            observed_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or(0),
        })
    }
}
