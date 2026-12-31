//! The session host roster on the host service: a [`HostRoster`] behind `HostService`'s
//! roster RPCs, with every port filled from what the daemon already holds.
//!
//! One function, [`wire_host_roster`], called from `open_served` after the Coder wiring: it
//! builds the directory, lifecycle, shell and disk adapters over the in-scope handles and returns
//! the service with [`RosterPort`] installed, beside the roster itself for the task tools'
//! `RosterHostIds`. It also starts the [`HostActivityPublisher`], which turns the roster's updates
//! and lifecycle-task endings into `host` activities on the session-notification bus for each
//! roster's owner. An unwired capability returns its real error — a
//! host that resolves to no shell says so, a disk that cannot be measured says so — never a
//! placeholder value.

mod adapters;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::host_roster_wiring::adapters::CoderDerivedParts;
use crate::host_roster_wiring::adapters::NoCoderVaults;
use crate::host_roster_wiring::adapters::RosterDaemonDisk;
use crate::host_roster_wiring::adapters::RosterHostDirectory;
use crate::host_roster_wiring::adapters::RosterShells;
use crate::host_roster_wiring::adapters::SystemRosterClock;
use async_trait::async_trait;
#[cfg(test)]
use prost::Message as _;
use tddy_daemon_rpc::exec_tool::task_tools::RosterHostIds;
use tddy_host_roster::activity::HostActivityPublisher;
#[cfg(test)]
use tddy_host_roster::DaemonDiskSource;
#[cfg(test)]
use tddy_host_roster::DiskProbeFailure;
use tddy_host_roster::{
    ConfiguredSessionOwners, HostRoster, HostRosterDeps, HostRosterStore, OsUsersOf, RosterPoller,
    RosterPort, SessionDirRosterSource, ShellForHost,
};
#[cfg(test)]
use tddy_host_roster_api::api::roster_values::HostDisk;
use tddy_host_service::coder_lifecycle::CoderLifecycleKind;
use tddy_host_service::coder_rest::CoderRestClient;
use tddy_host_service::coder_workspaces::CoderCredentialSource;
use tddy_host_service::host_lifecycle::{HostLifecycleResolver, HostLifecycles};
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_host_service::multi_host::{EligibleDaemonSource, LocalOnlyEligibleDaemonSource};

/// Everything [`wire_host_roster`] builds the roster's ports from: the handles `open_served`
/// already holds for the host service it is mounting.
pub struct HostRosterWiring {
    /// The brokered runner as-user reads go through on a supervised host.
    pub user_runner: Arc<tddy_spawn::brokered_user_runner::BackendUserRunner>,
    pub config: tddy_daemon_kernel::config::DaemonConfig,
    pub tddy_data_dir: PathBuf,
    pub user_resolver: tddy_daemon_kernel::SessionUserResolver,
    pub sessions_base_resolver: tddy_daemon_kernel::SessionsBaseResolver,
    pub eligible_daemon_source: Option<Arc<dyn EligibleDaemonSource>>,
    pub common_room_slot: Option<tddy_daemon_livekit::livekit_peer_forwarder::CommonRoomSlot>,
    pub credential_vaults: Option<Arc<tddy_credentials::SessionVaults>>,
    pub host_registry: Arc<dyn tddy_host_service::host_registry::HostRegistry>,
    pub task_registry: tddy_task::TaskRegistry,
    pub vm_manager: Arc<tddy_vm::VmManager>,
    /// The bus the roster's `host` activities are published on, for each roster's owner.
    pub session_notification_bus:
        Arc<tddy_session_activity::session_notifications::SessionNotificationBus>,
}

// One `CoderAccounts` behind the one credential source, so the account reads and the
// credential reads cannot disagree — mirroring `wire_coder`.
fn resolve_coder_credential_source(
    credential_vaults: &Option<Arc<tddy_credentials::SessionVaults>>,
    user_resolver: &tddy_daemon_kernel::SessionUserResolver,
) -> Arc<dyn CoderCredentialSource> {
    match credential_vaults {
        Some(vaults) => {
            let coder_accounts = Arc::new(tddy_accounts::CoderAccounts::new(
                Arc::clone(vaults) as Arc<dyn tddy_credentials::CredentialVaults>,
                user_resolver.clone(),
                Arc::new(
                    crate::coder_deployment_probe::HttpCoderDeploymentProbe::new(
                        reqwest::Client::new(),
                    ),
                ),
            ));
            Arc::new(
                crate::coder_credential_source::VaultCoderCredentialSource::new(coder_accounts),
            )
        }
        None => Arc::new(NoCoderVaults),
    }
}

// The Coder half of the directory, when vaults are wired: the accounts listing reads the
// vaults directly (`VaultCoderAccountSource` holds vaults, not `CoderAccounts`, so there is
// no second construction to share), the credentials and workspaces are the shared ones.
fn coder_derived_parts_for(
    credential_vaults: Option<&Arc<tddy_credentials::SessionVaults>>,
    credential_source: &Arc<dyn CoderCredentialSource>,
) -> Option<CoderDerivedParts> {
    credential_vaults.map(|vaults| CoderDerivedParts {
        accounts: Arc::new(
            crate::coder_credential_source::VaultCoderAccountSource::new(Arc::clone(vaults)),
        ),
        credentials: Arc::clone(credential_source),
        workspaces: Arc::new(
            crate::coder_workspace_source::HttpCoderWorkspaceSource::new(reqwest::Client::new()),
        ),
    })
}

// The lifecycles the roster resolves, over the one shared credential source — plus this
// daemon's library VMs, resolved through the shared VM manager.
fn roster_lifecycles(
    credential_source: Arc<dyn CoderCredentialSource>,
    vm_manager: Arc<tddy_vm::VmManager>,
    local_id: &str,
) -> Arc<dyn HostLifecycleResolver> {
    Arc::new(
        HostLifecycles::new(Arc::new(CoderLifecycleKind::new(
            credential_source,
            Arc::new(CoderRestClient::new(reqwest::Client::new())),
            PathBuf::from("coder"),
            Arc::new(tddy_task::OsLoggedProcesses),
            local_id.to_string(),
        )))
        .with_kind_provider(
            tddy_vm::host_lifecycle::VM_HOST_SEGMENT,
            Arc::new(tddy_vm::host_lifecycle::VmLifecycleKind::new(
                vm_manager,
                Arc::new(tddy_vm::OsProcessProbe) as Arc<dyn tddy_vm::ProcessProbe>,
                local_id.to_string(),
            )),
        ),
    )
}

// The directory over the in-scope handles: the known daemons plus this daemon's derived hosts.
fn build_roster_directory(
    config: &tddy_daemon_kernel::config::DaemonConfig,
    local_id: &str,
    host_registry: Arc<dyn tddy_host_service::host_registry::HostRegistry>,
    eligible_daemon_source: Option<Arc<dyn EligibleDaemonSource>>,
    coder: Option<CoderDerivedParts>,
    vm_manager: Arc<tddy_vm::VmManager>,
    user_runner: Arc<tddy_spawn::brokered_user_runner::BackendUserRunner>,
) -> Arc<RosterHostDirectory> {
    Arc::new(RosterHostDirectory {
        user_runner,
        config: config.clone(),
        local_id: local_id.to_string(),
        host_registry,
        eligible: eligible_daemon_source
            .unwrap_or_else(|| Arc::new(LocalOnlyEligibleDaemonSource::for_config(config))),
        coder,
        vm_manager,
    })
}

// The shells the roster reaches derived hosts through: the worktree target shells over the
// daemon's vaults, so a derived host resolves as a session start on it resolves — the disk
// probe, the install and the probe all resolve through this one port.
fn build_roster_shells(
    credential_vaults: Option<Arc<tddy_credentials::SessionVaults>>,
    user_resolver: tddy_daemon_kernel::SessionUserResolver,
) -> Arc<dyn ShellForHost> {
    Arc::new(RosterShells {
        shells: crate::coder_credential_source::worktree_target_shells(
            credential_vaults,
            user_resolver,
        ),
    }) as Arc<dyn ShellForHost>
}

// A daemon host's disk: this daemon's own from its data dir's filesystem, another's through
// `GetHostDisk` forwarded over the common room — the peer authenticates the token itself, so
// this forward carries none and a refusal there is the honest answer.
fn build_roster_daemon_disk(
    config: &tddy_daemon_kernel::config::DaemonConfig,
    local_id: &str,
    tddy_data_dir: &std::path::Path,
    common_room_slot: Option<tddy_daemon_livekit::livekit_peer_forwarder::CommonRoomSlot>,
) -> Arc<RosterDaemonDisk> {
    Arc::new(RosterDaemonDisk {
        local_id: local_id.to_string(),
        tddy_data_dir: tddy_data_dir.to_path_buf(),
        common_room: common_room_slot.map(|slot| {
            tddy_daemon_kernel::peer_forwarding::CommonRoom::new(
                tddy_daemon_livekit::LiveKitPeerForwarder::new(slot),
                config,
            )
        }),
    })
}

// The OS users whose sessions this daemon holds, read live at every lookup so an enrolment made
// while the daemon runs is answered too — the snapshot is taken per lookup, not once at wiring.
fn os_users_of(users: tddy_daemon_kernel::config::LiveUsers) -> OsUsersOf {
    Arc::new(move || {
        users
            .snapshot()
            .into_iter()
            .map(|mapping| mapping.os_user)
            .collect()
    })
}

/// The host ids on a session's roster, over the daemon's [`HostRoster`]: what the task tools'
/// scope reads through `RosterHostIds`.
///
/// The caller is resolved the same way the roster's other daemon callers resolve one
/// (`HostServiceImpl::roster_caller`): the signed-in person and the OS user their sessions run
/// as. A task-tool call carries no session token — only the session id — so the owner is found
/// by probing each mapped user's sessions dir for the session, then the same [`RosterCaller`]
/// is built. No new caller concept: the first owner whose dir holds the session answers.
pub struct RosterHostIdsOverRoster {
    roster: Arc<HostRoster>,
    sessions_base_of: tddy_daemon_kernel::SessionsBaseResolver,
    config: tddy_daemon_kernel::config::DaemonConfig,
}

impl RosterHostIdsOverRoster {
    pub fn new(
        roster: Arc<HostRoster>,
        sessions_base_of: tddy_daemon_kernel::SessionsBaseResolver,
        config: &tddy_daemon_kernel::config::DaemonConfig,
    ) -> Self {
        Self {
            roster,
            sessions_base_of,
            config: config.clone(),
        }
    }
}

#[async_trait]
impl RosterHostIds for RosterHostIdsOverRoster {
    async fn host_ids(&self, session_id: &str) -> Vec<String> {
        for mapping in self.config.users.snapshot() {
            let Some(base) = (self.sessions_base_of)(&mapping.os_user) else {
                continue;
            };
            if !tddy_core::unified_session_dir_path(&base, session_id).is_dir() {
                continue;
            }
            let caller = RosterCaller {
                subject: mapping.github_user,
                os_user: mapping.os_user,
            };
            match self.roster.entries(&caller, session_id).await {
                Ok(entries) => {
                    return entries.into_iter().map(|entry| entry.host_id).collect();
                }
                Err(error) => {
                    log::warn!(
                        "task tools: roster entries for session {session_id} are unreadable: {error}"
                    );
                    return Vec::new();
                }
            }
        }
        Vec::new()
    }
}

/// What [`wire_host_roster`] built: the service with [`RosterPort`] installed, beside the roster
/// itself for the task tools' `RosterHostIds`, and the lifecycles the host tools resolve through.
pub struct WiredHostRoster {
    pub host_service: tddy_host_service::HostServiceImpl,
    pub roster: Arc<HostRoster>,
    pub lifecycles: Arc<dyn HostLifecycleResolver>,
}

/// Install the host roster on `host_service`: the roster over the daemon's sessions dir, watched
/// by a poller ticking every five seconds, served through [`RosterPort`], with the
/// [`HostActivityPublisher`] publishing its changes and lifecycle-task endings on the bus.
#[must_use]
pub fn wire_host_roster(
    host_service: tddy_host_service::HostServiceImpl,
    wiring: HostRosterWiring,
) -> WiredHostRoster {
    let HostRosterWiring {
        user_runner,
        config,
        tddy_data_dir,
        user_resolver,
        sessions_base_resolver,
        eligible_daemon_source,
        common_room_slot,
        credential_vaults,
        host_registry,
        task_registry,
        vm_manager,
        session_notification_bus,
    } = wiring;
    let config = &config;
    let tddy_data_dir = tddy_data_dir.as_path();
    let local_id = tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(config);
    let credential_source = resolve_coder_credential_source(&credential_vaults, &user_resolver);
    let coder = coder_derived_parts_for(credential_vaults.as_ref(), &credential_source);
    let lifecycles = roster_lifecycles(credential_source, Arc::clone(&vm_manager), &local_id);
    let directory = build_roster_directory(
        config,
        &local_id,
        host_registry,
        eligible_daemon_source,
        coder,
        Arc::clone(&vm_manager),
        user_runner,
    );
    let shells = build_roster_shells(credential_vaults, user_resolver);
    let daemons = build_roster_daemon_disk(config, &local_id, tddy_data_dir, common_room_slot);
    let roster = Arc::new(HostRoster::new(HostRosterDeps {
        sessions_base_of: sessions_base_resolver.clone(),
        fs: Arc::new(tddy_fs::DiskFs),
        store: HostRosterStore::new(Arc::new(tddy_fs::DiskFs)),
        launch_scripts: tddy_host_roster::LaunchScriptStore::new(Arc::new(tddy_fs::DiskFs)),
        sessions: Arc::new(SessionDirRosterSource::new(
            std::sync::Arc::new(tddy_fs::DiskFs),
            local_id.clone(),
        )),
        directory,
        lifecycles: Arc::clone(&lifecycles),
        tasks: Arc::new(task_registry.clone()),
        disk: Arc::new(tddy_host_roster::RemoteShellDiskProbe::new(
            Arc::clone(&shells),
            daemons,
        )),
        shells,
        clock: Arc::new(SystemRosterClock),
        local_daemon_instance_id: local_id.clone(),
    }));
    let poller = Arc::new(RosterPoller::new(Arc::clone(&roster)));
    poller.clone().spawn(Duration::from_secs(5));
    // The publisher rides the same runtime context the poller's tick does: it subscribes to the
    // roster's updates and to the lifecycle-task endings, and publishes each as a `host` activity
    // on the bus, addressed to the roster's owner — the first configured OS user whose sessions
    // dir holds the session, resolved live from the users map and the sessions bases. The bus is
    // linked behind the interface's NotificationPublisher port, and the shared label rule behind
    // its SessionLabels port, exactly as the owner resolution read labels before this port: from
    // the disk, with no coding agents asked.
    HostActivityPublisher::new(
        Arc::clone(&roster),
        Arc::new(task_registry),
        session_notification_bus,
        Arc::new(ConfiguredSessionOwners::new(
            std::sync::Arc::new(tddy_fs::DiskFs),
            os_users_of(config.users.clone()),
            sessions_base_resolver,
            Arc::new(
                tddy_session_activity::session_notification_publishing::SessionLabelRule::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                    None,
                ),
            ),
        )),
    )
    .spawn();
    // The roster directory above lists this daemon's VMs, and the lifecycles resolve them — so
    // the service must also serve them as derived hosts, not only the SSH and Coder sources it
    // always builds.
    let vm_hosts = Arc::new(tddy_vm::derived::VmDerivedHosts::new(
        local_id.clone(),
        vm_manager,
    ));
    WiredHostRoster {
        host_service: host_service
            .with_derived_host_source(vm_hosts)
            .with_host_roster(Arc::new(RosterPort::new(Arc::clone(&roster), poller))),
        roster,
        lifecycles,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_roster_wiring::adapters::RosterDaemonDisk;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use tddy_daemon_extensions::PeerForwarder;
    use tddy_rpc::Status;
    use tddy_service::proto::host::{GetHostDiskResponse, HostDisk as ProtoDisk};
    use tokio::sync::mpsc;

    const LOCAL: &str = "mantas-udoo-ros";
    const PEER: &str = "laptop";
    const GIB: u64 = 1024 * 1024 * 1024;

    /// What the fake transport was asked, and what it answers per peer.
    struct TheRoom {
        answers: Mutex<BTreeMap<String, Result<Vec<u8>, Status>>>,
        asked: Mutex<Vec<(String, String, String)>>,
    }

    impl TheRoom {
        fn answering(self, peer: &str, raw: Result<Vec<u8>, Status>) -> Self {
            self.answers.lock().unwrap().insert(peer.to_string(), raw);
            self
        }

        fn calls_to(&self, peer: &str) -> Vec<(String, String)> {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .filter(|(asked, _, _)| asked.as_str() == peer)
                .map(|(_, service, method)| (service.clone(), method.clone()))
                .collect()
        }
    }

    impl Default for TheRoom {
        fn default() -> Self {
            Self {
                answers: Mutex::new(BTreeMap::new()),
                asked: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl PeerForwarder for TheRoom {
        async fn is_connected(&self) -> bool {
            true
        }

        async fn call_unary(
            &self,
            peer_id: &str,
            service: &str,
            method: &str,
            _body: Vec<u8>,
        ) -> Result<Vec<u8>, Status> {
            self.asked.lock().unwrap().push((
                peer_id.to_string(),
                service.to_string(),
                method.to_string(),
            ));
            self.answers
                .lock()
                .unwrap()
                .get(peer_id)
                .cloned()
                .unwrap_or_else(|| {
                    Err(Status::unavailable(format!(
                        "no answer scripted for {peer_id}"
                    )))
                })
        }

        async fn call_server_stream(
            &self,
            _peer_id: &str,
            _service: &str,
            _method: &str,
            _body: Vec<u8>,
        ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
            Err(Status::unimplemented("no streams in this fake"))
        }
    }

    fn a_daemon_disk(room: Option<Arc<TheRoom>>) -> RosterDaemonDisk {
        RosterDaemonDisk {
            local_id: LOCAL.to_string(),
            tddy_data_dir: std::env::temp_dir(),
            common_room: room.map(|room| {
                tddy_daemon_kernel::peer_forwarding::CommonRoom::new(
                    room,
                    &tddy_daemon_kernel::config::DaemonConfig::default(),
                )
            }),
        }
    }

    #[tokio::test]
    async fn the_local_daemons_disk_is_measured_from_the_filesystem_of_its_data_dir() {
        // Given — this daemon's own entry, with no common room to forward through
        let daemons = a_daemon_disk(None);

        // When
        let disk = daemons
            .disk_of(LOCAL)
            .await
            .expect("the local disk is measured");

        // Then — a reading of a real filesystem; only that it read one is deterministic
        assert!(disk.free_bytes > 0, "expected a measured free-byte count");
        assert!(disk.total_bytes >= disk.free_bytes);
    }

    #[tokio::test]
    async fn a_peer_daemons_disk_is_measured_through_the_forwarded_get_host_disk() {
        // Given — the peer answers GetHostDisk with its own reading
        let answer = GetHostDiskResponse {
            disk: Some(ProtoDisk {
                free_bytes: 412 * GIB,
                total_bytes: 1024 * GIB,
                low: false,
                observed_unix_ms: 7,
            }),
        };
        let room = Arc::new(TheRoom::default().answering(PEER, Ok(answer.encode_to_vec())));
        let daemons = a_daemon_disk(Some(Arc::clone(&room)));

        // When
        let disk = daemons
            .disk_of(PEER)
            .await
            .expect("the peer's disk is measured");

        // Then — the peer's reading, carried by the roster's disk port
        assert_eq!(
            disk,
            HostDisk {
                free_bytes: 412 * GIB,
                total_bytes: 1024 * GIB,
                low: false,
                observed_unix_ms: 7,
            }
        );
        assert_eq!(
            room.calls_to(PEER),
            vec![("host.HostService".to_string(), "GetHostDisk".to_string())]
        );
    }

    #[tokio::test]
    async fn a_peer_that_does_not_know_the_disk_method_is_an_older_daemon_not_an_unreachable_one() {
        // Given — a peer whose build predates the roster's disk probe
        let room = Arc::new(
            TheRoom::default()
                .answering(PEER, Err(Status::not_found("Unknown method: GetHostDisk"))),
        );
        let daemons = a_daemon_disk(Some(Arc::clone(&room)));

        // When
        let answered = daemons.disk_of(PEER).await;

        // Then — the explicit older-daemon state, never an unreachable host
        assert_eq!(answered, Err(DiskProbeFailure::OlderDaemon));
    }

    #[tokio::test]
    async fn any_other_peer_refusal_is_the_hosts_unreachable_reason() {
        // Given — the peer is gone from the room
        let room = Arc::new(TheRoom::default().answering(
            PEER,
            Err(Status::unavailable(
                "the peer's RPC participant did not answer",
            )),
        ));
        let daemons = a_daemon_disk(Some(Arc::clone(&room)));

        // When
        let answered = daemons.disk_of(PEER).await;

        // Then — the status's own words, as the unreachable reason
        assert_eq!(
            answered,
            Err(DiskProbeFailure::Unreachable(
                "UNAVAILABLE: the peer's RPC participant did not answer".to_string()
            ))
        );
    }
}
