use async_trait::async_trait;
use prost::Message as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tddy_host_roster::{
    DaemonDiskSource, DiskProbeFailure, HostDescription, HostDisk, RosterClock, RosterError,
    RosterHostKind, ShellForHost,
};
use tddy_host_service::coder_derived_hosts::{CoderAccountSource, CoderDerivedHosts};
use tddy_host_service::coder_workspaces::{CoderCredentialError, CoderCredentialSource};
use tddy_host_service::derived_hosts::{DerivedHostKind, DerivedHostSource, SshConfigDerivedHosts};
use tddy_host_service::host_private_key::SpawnedHostUserFiles;
use tddy_host_service::host_registry::{local_host_sighting, now_unix_ms as registry_now_ms};
use tddy_host_service::multi_host::EligibleDaemonSource;
use tddy_remote_shell::RemoteShell;

/// A [`CoderCredentialSource`] for a daemon started without Coder accounts: every read is refused
/// as a locked vault, the same refusal a sealed vault gives.
pub(super) struct NoCoderVaults;

impl CoderCredentialSource for NoCoderVaults {
    fn credentials_for(
        &self,
        _subject: &str,
        _account_id: &str,
    ) -> Result<tddy_remote_shell::CoderCredentials, CoderCredentialError> {
        Err(CoderCredentialError::VaultLocked)
    }
}

/// What a person can add by hand: the known daemon hosts plus the SSH and Coder hosts derived
/// from this daemon. Sources registered on the service with `with_derived_host_source` are not
/// visible here — that builder state lives inside the service, so the roster only replicates the
/// two sources the service always builds.
pub(super) struct RosterHostDirectory {
    /// The brokered runner as-user reads go through on a supervised host.
    pub(super) user_runner: Option<Arc<tddy_spawn::brokered_user_runner::BackendUserRunner>>,
    pub(super) config: tddy_daemon_kernel::config::DaemonConfig,
    pub(super) local_id: String,
    pub(super) host_registry: Arc<dyn tddy_host_service::host_registry::HostRegistry>,
    pub(super) eligible: Arc<dyn EligibleDaemonSource>,
    pub(super) coder: Option<CoderDerivedParts>,
    pub(super) vm_manager: Arc<tddy_vm::VmManager>,
}

/// The Coder half of the directory: this daemon's vaults read as one subject's accounts, with the
/// shared credential source and the deployment listing.
pub(super) struct CoderDerivedParts {
    pub(super) accounts: Arc<dyn CoderAccountSource>,
    pub(super) credentials: Arc<dyn CoderCredentialSource>,
    pub(super) workspaces: Arc<dyn tddy_host_service::coder_workspaces::CoderWorkspaceSource>,
}

impl RosterHostDirectory {
    // A hand-added daemon is one the Hosts screen knows, so it is checked first: the durable
    // registry joined with the live roster, the same join `list_known_hosts` serves.
    fn known_daemon_description(&self, host_id: &str) -> Option<HostDescription> {
        let known = self.host_registry.known_hosts(
            &self.eligible.list_eligible_daemons(),
            &local_host_sighting(&self.config),
            registry_now_ms(),
        );
        known
            .iter()
            .find(|view| view.host.instance_id == host_id)
            .map(|view| HostDescription {
                label: view.host.label.clone(),
                kind: RosterHostKind::Daemon,
            })
    }

    // The CLI the service asks with, probed per call because the tooling cache is the service's
    // own. A manual add is rare, so freshness beats caching here.
    async fn coder_cli_status(
        &self,
        os_user: &str,
    ) -> tddy_host_service::host_tooling::CoderCliStatus {
        let probe_config = self.config.clone();
        let probe_user = os_user.to_string();
        let user_runner = self.user_runner.clone();
        tokio::task::spawn_blocking(move || {
            use tddy_host_service::host_tooling::HostToolingProbe as _;
            let probe = tddy_host_service::host_tooling::SubprocessHostToolingProbe::for_config(
                &probe_config,
                std::sync::Arc::new(tddy_fs::DiskFs),
            );
            let probe = match &user_runner {
                Some(runner) => probe.with_user_runner(Arc::clone(runner)),
                None => probe,
            };
            probe.probe(&probe_user, None).coder_cli
        })
        .await
        .unwrap_or_else(|_| tddy_host_service::host_tooling::CoderCliStatus::not_installed())
    }

    // The derived hosts of this daemon: its SSH config aliases, then — when vaults are wired —
    // the subject's Coder workspaces — then this daemon's library VMs. A source that cannot be
    // read contributes nothing.
    async fn derived_hosts_for(
        &self,
        subject: &str,
        os_user: &str,
    ) -> Vec<tddy_service::proto::host::DerivedHost> {
        let user_files = match &self.user_runner {
            Some(runner) => SpawnedHostUserFiles::new(std::sync::Arc::new(tddy_fs::DiskFs))
                .with_user_runner(Arc::clone(runner)),
            None => SpawnedHostUserFiles::new(std::sync::Arc::new(tddy_fs::DiskFs)),
        };
        let mut derived = SshConfigDerivedHosts::new(
            Arc::new(user_files) as Arc<dyn tddy_host_service::host_private_key::HostUserFiles>,
            self.local_id.clone(),
        )
        .list(os_user)
        .await
        .unwrap_or_default();
        if let Some(coder) = &self.coder {
            let coder_cli = self.coder_cli_status(os_user).await;
            let source = CoderDerivedHosts::new(
                self.local_id.clone(),
                subject,
                Arc::clone(&coder.accounts),
                Arc::clone(&coder.credentials),
                Arc::clone(&coder.workspaces),
                coder_cli,
            );
            derived.extend(source.list(os_user).await.unwrap_or_default());
        }
        let vms = tddy_vm::derived::VmDerivedHosts::new(
            self.local_id.clone(),
            Arc::clone(&self.vm_manager),
        );
        derived.extend(vms.list(os_user).await.unwrap_or_default());
        derived
    }
}

// What an SSH, Coder or VM host reads as: only those three kinds are derived here, so
// anything else is not a host this directory knows — never a guessed kind.
fn describe_derived_host(
    derived: Vec<tddy_service::proto::host::DerivedHost>,
    host_id: &str,
) -> Result<HostDescription, RosterError> {
    derived
        .into_iter()
        .find(|host| host.id == host_id)
        .and_then(|host| {
            let kind = if host.kind == DerivedHostKind::Ssh as i32 {
                RosterHostKind::Ssh
            } else if host.kind == DerivedHostKind::Coder as i32 {
                RosterHostKind::Coder
            } else if host.kind == DerivedHostKind::Vm as i32 {
                RosterHostKind::Vm
            } else {
                return None;
            };
            Some(HostDescription {
                label: host.label,
                kind,
            })
        })
        .ok_or_else(|| RosterError::UnknownHost(host_id.to_string()))
}

#[async_trait]
impl tddy_host_roster::HostDirectory for RosterHostDirectory {
    async fn describe(&self, subject: &str, host_id: &str) -> Result<HostDescription, RosterError> {
        let os_user = self
            .config
            .os_user_for_github(subject)
            .ok_or_else(|| RosterError::UnknownHost(host_id.to_string()))?;
        if let Some(description) = self.known_daemon_description(host_id) {
            return Ok(description);
        }
        // What matches nothing known is unknown: the SSH aliases, then the Coder workspaces.
        let derived = self.derived_hosts_for(subject, &os_user).await;
        describe_derived_host(derived, host_id)
    }
}

/// The remote shell of an SSH or Coder host, resolved as a session start resolves it: an SSH
/// alias through its transport, a Coder workspace through the owner's vault credentials. A daemon
/// host id names no shell — its disk is measured through [`RosterDaemonDisk`] instead.
pub(super) struct RosterShells {
    pub(super) shells: Arc<dyn tddy_worktree_service::target_worktrees::TargetShells>,
}

#[async_trait]
impl ShellForHost for RosterShells {
    async fn shell_for(
        &self,
        subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn RemoteShell>, String> {
        let parts: Vec<&str> = host_id.split('/').collect();
        let target = match parts.as_slice() {
            [_, "ssh", alias] if !alias.is_empty() => {
                tddy_core::SessionTarget::ssh(alias.to_string())
            }
            [_, "coder", account, owner, workspace]
                if !account.is_empty() && !owner.is_empty() && !workspace.is_empty() =>
            {
                tddy_core::SessionTarget::coder(
                    account.to_string(),
                    owner.to_string(),
                    workspace.to_string(),
                )
            }
            _ => return Err(format!("host {host_id} has no remote shell")),
        };
        self.shells
            .shell_for(&target, subject)
            .await
            .map_err(|status| status.to_string())
    }
}

/// A daemon host's free disk: this daemon's own from its data dir's filesystem, another's through
/// `GetHostDisk` forwarded over the common room.
pub(super) struct RosterDaemonDisk {
    pub(super) local_id: String,
    pub(super) tddy_data_dir: PathBuf,
    pub(super) common_room: Option<tddy_daemon_kernel::peer_forwarding::CommonRoom>,
}

#[async_trait]
impl DaemonDiskSource for RosterDaemonDisk {
    async fn disk_of(&self, daemon_instance_id: &str) -> Result<HostDisk, DiskProbeFailure> {
        if daemon_instance_id == self.local_id {
            let space = tddy_worktree_service::filesystem_space::local_filesystem_space(
                &self.tddy_data_dir,
            )
            .ok_or_else(|| {
                DiskProbeFailure::Unreachable(format!(
                    "could not measure the filesystem holding {}",
                    self.tddy_data_dir.display()
                ))
            })?;
            return Ok(HostDisk {
                free_bytes: space.free_bytes,
                total_bytes: space.total_bytes,
                low: tddy_worktree_service::filesystem_space::free_space_is_low(space.free_bytes),
                observed_unix_ms: system_now_ms(),
            });
        }
        let room = self.common_room.as_ref().ok_or_else(|| {
            DiskProbeFailure::Unreachable(format!(
                "this daemon has no common-room connection to {daemon_instance_id}"
            ))
        })?;
        // The peer authenticates the token itself; this forward carries none, so a peer that
        // requires one refuses — and that refusal is the honest answer, not a silent zero.
        let request = tddy_service::proto::host::GetHostDiskRequest {
            session_token: String::new(),
            daemon_instance_id: daemon_instance_id.to_string(),
        };
        let raw = room
            .forward_to_peer(
                daemon_instance_id,
                "host.HostService",
                "GetHostDisk",
                request.encode_to_vec(),
            )
            .await
            .map_err(|status| tddy_host_roster::peer_disk_failure(&status))?;
        let response = tddy_service::proto::host::GetHostDiskResponse::decode(raw.as_slice())
            .map_err(|error| {
                DiskProbeFailure::Unreachable(format!(
                    "decode GetHostDisk response from peer: {error}"
                ))
            })?;
        let disk = response.disk.ok_or_else(|| {
            DiskProbeFailure::Unreachable(format!(
                "peer {daemon_instance_id} answered GetHostDisk without a disk"
            ))
        })?;
        Ok(HostDisk {
            free_bytes: disk.free_bytes,
            total_bytes: disk.total_bytes,
            low: disk.low,
            observed_unix_ms: disk.observed_unix_ms,
        })
    }
}

/// The wall clock in unix milliseconds; 0 when the clock is before the epoch.
pub(super) struct SystemRosterClock;

impl RosterClock for SystemRosterClock {
    fn now_unix_ms(&self) -> u64 {
        system_now_ms()
    }
}

fn system_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}
