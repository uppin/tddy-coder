//! Free disk per host kind: a daemon host through its `DaemonDiskSource` (local `df`, or
//! `GetHostDisk` of another daemon); an SSH / Coder / VM host by running `df -Pk "$HOME"` over its
//! remote shell under `PROBE_DEADLINE`. The probe's failure is the host's unreachable reason —
//! except a daemon that answers it does not know the disk method: that one stays reachable, as an
//! older daemon, and [`peer_disk_failure`] is what tells the two refusals apart.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_host_roster_api::api::roster_values::{HostDisk, RosterHostKind};
use tddy_remote_shell_api::api::ExecRequest;
use tddy_rpc::{Code, Status};

use crate::ports::{DaemonDiskSource, DiskProbe, DiskProbeFailure, ShellForHost};

/// A peer's refusal to answer `GetHostDisk`, as the roster's disk failure names it. The generated
/// dispatch's `Unknown method: <method>` NOT_FOUND is the one refusal that is not an unreachable
/// daemon: it is a daemon whose build predates the method — there, answering, just too old to
/// report disk. Every other refusal is the host's unreachable reason, in the status's words.
pub fn peer_disk_failure(status: &Status) -> DiskProbeFailure {
    if status.code == Code::NotFound && status.message.starts_with("Unknown method:") {
        DiskProbeFailure::OlderDaemon
    } else {
        DiskProbeFailure::Unreachable(status.to_string())
    }
}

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
    ) -> Result<HostDisk, DiskProbeFailure> {
        if kind == RosterHostKind::Daemon {
            return self.daemons.disk_of(host_id).await;
        }
        let shell = self
            .shells
            .shell_for(subject, host_id)
            .await
            .map_err(DiskProbeFailure::Unreachable)?;
        let output = shell
            .exec(ExecRequest::new("df -Pk \"$HOME\"").within(crate::PROBE_DEADLINE))
            .await
            .map_err(|err| DiskProbeFailure::Unreachable(err.to_string()))?;
        if output.status != 0 {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let trimmed = stderr.trim();
            if trimmed.is_empty() {
                return Err(DiskProbeFailure::Unreachable(format!(
                    "df exited with status {}",
                    output.status
                )));
            }
            return Err(DiskProbeFailure::Unreachable(trimmed.to_string()));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let space = tddy_worktree_service_api::api::filesystem_space::parse_df_portable(&stdout)
            .ok_or_else(|| {
                DiskProbeFailure::Unreachable(format!(
                    "df printed unreadable output: {}",
                    stdout.trim()
                ))
            })?;
        Ok(HostDisk {
            free_bytes: space.free_bytes,
            total_bytes: space.total_bytes,
            low: tddy_worktree_service_api::api::filesystem_space::free_space_is_low(
                space.free_bytes,
            ),
            observed_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or(0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_not_found_unknown_method_answer_names_an_older_daemon_not_an_unreachable_one() {
        // Given — the peer's generated dispatch refusing the method it was not built with
        let refused = Status::not_found("Unknown method: GetHostDisk");

        // When
        let failure = peer_disk_failure(&refused);

        // Then
        assert_eq!(failure, DiskProbeFailure::OlderDaemon);
    }

    #[test]
    fn any_other_peer_refusal_is_the_hosts_unreachable_reason() {
        // Given — the peer is gone from the room
        let refused = Status::unavailable("the peer's RPC participant did not answer");

        // When
        let failure = peer_disk_failure(&refused);

        // Then — the status's own words, as the unreachable reason
        assert_eq!(
            failure,
            DiskProbeFailure::Unreachable(
                "UNAVAILABLE: the peer's RPC participant did not answer".to_string()
            )
        );
    }

    #[test]
    fn a_not_found_that_names_no_unknown_method_is_still_an_unreachable_host() {
        // Given — a NOT_FOUND that is about the host, not about the method
        let refused = Status::not_found("unknown or not connected daemon_instance_id \"x\"");

        // When
        let failure = peer_disk_failure(&refused);

        // Then
        assert_eq!(
            failure,
            DiskProbeFailure::Unreachable(
                "NOT_FOUND: unknown or not connected daemon_instance_id \"x\"".to_string()
            )
        );
    }
}
