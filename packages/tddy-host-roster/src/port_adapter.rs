//! `RosterPort`: the roster as `HostService` serves it (`HostRosterPort`), in proto terms.
//! `UnknownHost` → NOT_FOUND, `NotOwner` → PERMISSION_DENIED, `NoSuchSession` → NOT_FOUND, the rest
//! → INTERNAL.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_host_roster_api::api::launch_scripts::HostLaunchScript as ModelScript;
use tddy_host_roster_api::api::roster_values::{
    DiskReading, Reachability, RosterError, RosterHostKind, RosterHostView, RosterOrigin,
};
use tddy_host_roster_scripts::repo_key_for;
use tddy_host_service_api::api::host_lifecycle::{HostLifecycleState, HostPower};
use tddy_host_service_api::api::host_roster_port::{HostRosterPort, RosterCaller};
use tddy_rpc::Status;
use tddy_service_interface::proto::host::{
    HostDisk as ProtoDisk, HostLaunchScript as ProtoScript,
    HostLifecycleCapabilities as ProtoCapabilities, HostLifecycleState as ProtoState,
    HostPowerState, HostRosterEvent, RosterHost, RosterHostKindProto, RunningTaskRef as ProtoTask,
};
use tokio::sync::mpsc;

use crate::poller::RosterPoller;
use crate::roster::HostRoster;

/// The proto form of one live entry.
pub fn roster_host_of(view: &RosterHostView) -> RosterHost {
    let kind = match view.entry.kind {
        RosterHostKind::Daemon => RosterHostKindProto::RosterHostKindDaemon,
        RosterHostKind::Ssh => RosterHostKindProto::RosterHostKindSsh,
        RosterHostKind::Coder => RosterHostKindProto::RosterHostKindCoder,
        RosterHostKind::Vm => RosterHostKindProto::RosterHostKindVm,
    };
    // A manual entry carries when it was added; an automatic one carries the sessions it came from.
    let (manual, via_session_ids, added_unix_ms) = match &view.entry.origin {
        RosterOrigin::Manual { added_unix_ms } => (true, Vec::new(), *added_unix_ms),
        RosterOrigin::Auto { via_sessions } => (false, via_sessions.clone(), 0),
    };
    // Unknown means never probed, which reads as unreachable with nothing yet to say why.
    let (reachable, unreachable_reason) = match &view.reachability {
        Reachability::Reachable => (true, String::new()),
        Reachability::Unreachable(reason) => (false, reason.clone()),
        Reachability::Unknown => (false, String::new()),
    };
    // The disk reading and the older-daemon state are exclusive: a reading carries the numbers,
    // the older-daemon state carries the request to update the daemon, and neither is no reading.
    let (disk, disk_needs_newer_daemon) = match view.disk {
        DiskReading::Measured(disk) => (
            Some(ProtoDisk {
                free_bytes: disk.free_bytes,
                total_bytes: disk.total_bytes,
                low: disk.low,
                observed_unix_ms: disk.observed_unix_ms,
            }),
            false,
        ),
        DiskReading::NeedsNewerDaemon => (None, true),
        DiskReading::NotMeasured => (None, false),
    };
    RosterHost {
        host_id: view.entry.host_id.clone(),
        label: view.entry.label.clone(),
        kind: kind as i32,
        manual,
        via_session_ids,
        added_unix_ms,
        reachable,
        unreachable_reason,
        lifecycle: view.lifecycle.as_ref().map(proto_state_of),
        running_task: view.running_task.as_ref().map(|task| ProtoTask {
            task_id: task.task_id.clone(),
            daemon_instance_id: task.daemon_instance_id.clone(),
            kind: task.kind.clone(),
        }),
        disk,
        disk_needs_newer_daemon,
    }
}

/// The last-observed lifecycle as the wire names it, like
/// `tddy-host-service`'s own `proto_state`: the provider's words travel in `power_detail`.
fn proto_state_of(state: &HostLifecycleState) -> ProtoState {
    let (power, power_detail) = match &state.power {
        HostPower::Running => (HostPowerState::HostPowerRunning, String::new()),
        HostPower::Stopped => (HostPowerState::HostPowerStopped, String::new()),
        HostPower::Starting => (HostPowerState::HostPowerStarting, String::new()),
        HostPower::Stopping => (HostPowerState::HostPowerStopping, String::new()),
        HostPower::Failed(detail) => (HostPowerState::HostPowerFailed, detail.clone()),
        HostPower::Unknown(word) => (HostPowerState::HostPowerUnknown, word.clone()),
    };
    ProtoState {
        host_id: state.host_id.clone(),
        power: power as i32,
        power_detail,
        shutdown_at_unix_ms: state.shutdown_at_unix_ms,
        capabilities: Some(ProtoCapabilities {
            start: state.capabilities.start,
            stop: state.capabilities.stop,
            set_shutdown: state.capabilities.set_shutdown,
            extend_shutdown: state.capabilities.extend_shutdown,
            cancel_shutdown: state.capabilities.cancel_shutdown,
        }),
        observed_unix_ms: state.observed_unix_ms,
    }
}

/// A roster refusal as its RPC status; the reason travels in the message.
fn roster_status(error: RosterError) -> Status {
    match error {
        RosterError::UnknownHost(_) => Status::not_found(error.to_string()),
        RosterError::NotOwner(_) => Status::permission_denied(error.to_string()),
        RosterError::NoSuchSession(_) => Status::not_found(error.to_string()),
        RosterError::NoLaunchScripts(_) => Status::failed_precondition(error.to_string()),
        RosterError::Store(_) | RosterError::Source(_) => Status::internal(error.to_string()),
    }
}

/// [`HostRosterPort`] over a [`HostRoster`]; a watch also keeps the session on the poller.
pub struct RosterPort {
    roster: Arc<HostRoster>,
    poller: Arc<RosterPoller>,
}

impl RosterPort {
    pub fn new(roster: Arc<HostRoster>, poller: Arc<RosterPoller>) -> Self {
        Self { roster, poller }
    }
}

#[async_trait]
impl HostRosterPort for RosterPort {
    async fn list(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHost>, Status> {
        let view = self
            .roster
            .view(caller, session_id)
            .await
            .map_err(roster_status)?;
        Ok(view.iter().map(roster_host_of).collect())
    }

    async fn watch(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<mpsc::Receiver<Result<HostRosterEvent, Status>>, Status> {
        self.poller.watch(caller.clone(), session_id);
        // Subscribe before the snapshot so no change between the two is missed.
        let mut updates = self.roster.subscribe();
        let snapshot = self
            .roster
            .view(caller, session_id)
            .await
            .map_err(roster_status)?;
        let (tx, rx) = mpsc::channel(64);
        let roster = Arc::clone(&self.roster);
        let caller = caller.clone();
        let session_id = session_id.to_string();
        tokio::spawn(async move {
            let snapshot = HostRosterEvent {
                hosts: snapshot.iter().map(roster_host_of).collect(),
            };
            if tx.send(Ok(snapshot)).await.is_err() {
                return;
            }
            loop {
                tokio::select! {
                    update = updates.recv() => match update {
                        Ok(update) => {
                            if update.session_id != session_id {
                                continue;
                            }
                            let event = HostRosterEvent {
                                hosts: update.current.iter().map(roster_host_of).collect(),
                            };
                            if tx.send(Ok(event)).await.is_err() {
                                break;
                            }
                        }
                        // Missed updates: the snapshot above is stale, so re-read the whole view.
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                            let event = match roster.view(&caller, &session_id).await {
                                Ok(view) => Ok(HostRosterEvent {
                                    hosts: view.iter().map(roster_host_of).collect(),
                                }),
                                Err(error) => Err(roster_status(error)),
                            };
                            if tx.send(event).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    },
                    // The subscriber is gone; without this the pump would idle forever.
                    _ = tx.closed() => break,
                }
            }
        });
        Ok(rx)
    }

    async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterHost, Status> {
        let entry = self
            .roster
            .add(caller, session_id, host_id)
            .await
            .map_err(roster_status)?;
        let view = self
            .roster
            .view(caller, session_id)
            .await
            .map_err(roster_status)?;
        match view.into_iter().find(|seen| seen.entry.host_id == host_id) {
            Some(seen) => Ok(roster_host_of(&seen)),
            // Added but not yet probed: answer the entry itself, without live state.
            None => Ok(roster_host_of(&RosterHostView {
                entry,
                reachability: Reachability::Unknown,
                lifecycle: None,
                running_task: None,
                disk: DiskReading::NotMeasured,
            })),
        }
    }

    async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, Status> {
        self.roster
            .remove(caller, session_id, host_id)
            .await
            .map_err(roster_status)
    }

    async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<ProtoScript, Status> {
        let stored = self
            .roster
            .put_launch_script(caller, session_id, host_id, name, body)
            .await
            .map_err(roster_status)?;
        Ok(script_of(&stored))
    }

    async fn get_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<Vec<ProtoScript>, Status> {
        let set = self
            .roster
            .launch_script_set(caller, session_id, host_id)
            .await
            .map_err(roster_status)?;
        Ok(set.scripts.iter().map(script_of).collect())
    }

    async fn launch_script_example(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(String, RosterHostKindProto), Status> {
        let (body, kind) = self
            .roster
            .launch_script_example(caller, session_id, host_id)
            .await
            .map_err(roster_status)?;
        Ok((body.to_string(), kind_of(kind)))
    }

    async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<ProtoScript>, String), Status> {
        let (installed, probe_output) = self
            .roster
            .install_launch_scripts(caller, session_id, host_id)
            .await
            .map_err(roster_status)?;
        Ok((installed.iter().map(script_of).collect(), probe_output))
    }

    async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<String, Status> {
        self.roster
            .probe_launch_scripts(caller, session_id, host_id)
            .await
            .map_err(roster_status)
    }

    async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(ProtoScript, String), Status> {
        let (stored, repo_key) = self
            .roster
            .put_worktree_launch_script(caller, session_id, host_id, repo, name, body)
            .await
            .map_err(roster_status)?;
        Ok((script_of(&stored), repo_key))
    }

    async fn get_worktree_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
    ) -> Result<(Vec<ProtoScript>, String), Status> {
        let set = self
            .roster
            .worktree_launch_script_set(caller, session_id, host_id, repo)
            .await
            .map_err(roster_status)?;
        Ok((
            set.scripts.iter().map(script_of).collect(),
            repo_key_for(repo),
        ))
    }
}

/// The proto form of one cached launch script.
fn script_of(script: &ModelScript) -> ProtoScript {
    ProtoScript {
        name: script.name.clone(),
        body: script.body.clone(),
        sha256: script.sha256.clone(),
        updated_unix_ms: script.updated_unix_ms,
        installed_sha256: script.installed_sha256.clone().unwrap_or_default(),
    }
}

/// The proto kind of a roster entry's kind.
fn kind_of(kind: RosterHostKind) -> RosterHostKindProto {
    match kind {
        RosterHostKind::Daemon => RosterHostKindProto::RosterHostKindDaemon,
        RosterHostKind::Ssh => RosterHostKindProto::RosterHostKindSsh,
        RosterHostKind::Coder => RosterHostKindProto::RosterHostKindCoder,
        RosterHostKind::Vm => RosterHostKindProto::RosterHostKindVm,
    }
}
