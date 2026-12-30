//! The roster RPCs and `GetHostDisk`. The roster ones are routed to the daemon holding the session
//! (`daemon_instance_id`), then served through the `HostRosterPort` with the caller's subject and OS
//! user; `GetHostDisk` is routed to the daemon it names and answered from its data dir's filesystem.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use std::time::{SystemTime, UNIX_EPOCH};

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    AddRosterHostRequest, AddRosterHostResponse, GetHostDiskRequest, GetHostDiskResponse,
    GetHostLaunchScriptExampleRequest, GetHostLaunchScriptExampleResponse,
    GetHostLaunchScriptsRequest, GetHostLaunchScriptsResponse, GetHostWorktreeLaunchScriptsRequest,
    GetHostWorktreeLaunchScriptsResponse, HostDisk, HostRosterEvent,
    InstallHostLaunchScriptsRequest, InstallHostLaunchScriptsResponse, ListHostRosterRequest,
    ListHostRosterResponse, ProbeHostLaunchScriptsRequest, ProbeHostLaunchScriptsResponse,
    PutHostLaunchScriptRequest, PutHostLaunchScriptResponse, PutHostWorktreeLaunchScriptRequest,
    PutHostWorktreeLaunchScriptResponse, RemoveRosterHostRequest, RemoveRosterHostResponse,
    WatchHostRosterRequest,
};
use tokio_stream::wrappers::ReceiverStream;

use super::HostServiceImpl;
use crate::host_roster_port::RosterCaller;

impl HostServiceImpl {
    /// The caller behind `session_token`: the signed-in person and the OS user their sessions run
    /// as. A person with no OS-user mapping has no sessions anywhere, so the roster refuses them
    /// rather than serving another user's hosts.
    fn roster_caller(&self, session_token: &str) -> Result<RosterCaller, Status> {
        let subject = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = self
            .config
            .os_user_for_github(&subject)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        Ok(RosterCaller { subject, os_user })
    }

    pub(crate) async fn list_host_roster_impl(
        &self,
        request: Request<ListHostRosterRequest>,
    ) -> Result<Response<ListHostRosterResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        // A roster belongs to the daemon that keeps the session, not to the one the browser
        // happened to reach: answered locally, this daemon would hand back its own roster wearing
        // the addressed host's name.
        if let Some(answered) = self
            .rpc_served_by_peer("ListHostRoster", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let hosts = self.host_roster.list(&caller, &req.session_id).await?;
        Ok(Response::new(ListHostRosterResponse { hosts }))
    }

    pub(crate) async fn watch_host_roster_impl(
        &self,
        request: Request<WatchHostRosterRequest>,
    ) -> Result<Response<ReceiverStream<Result<HostRosterEvent, Status>>>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        // A peer's frames arrive over an unbounded channel, while this RPC's stream type is a
        // `ReceiverStream` over a bounded one; the forwarding task adapts between them, and ends
        // the local stream when either side goes away.
        if let Some(mut peer_rx) = self
            .stream_served_by_peer("WatchHostRoster", &req.daemon_instance_id, &req)
            .await?
        {
            let (tx, rx) = tokio::sync::mpsc::channel::<Result<HostRosterEvent, Status>>(8);
            tokio::spawn(async move {
                while let Some(frame) = peer_rx.recv().await {
                    if tx.send(frame).await.is_err() {
                        break;
                    }
                }
            });
            return Ok(Response::new(ReceiverStream::new(rx)));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let rx = self.host_roster.watch(&caller, &req.session_id).await?;
        Ok(Response::new(ReceiverStream::new(rx)))
    }

    pub(crate) async fn add_roster_host_impl(
        &self,
        request: Request<AddRosterHostRequest>,
    ) -> Result<Response<AddRosterHostResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("AddRosterHost", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let host = self
            .host_roster
            .add(&caller, &req.session_id, &req.host_id)
            .await?;
        Ok(Response::new(AddRosterHostResponse { host: Some(host) }))
    }

    pub(crate) async fn remove_roster_host_impl(
        &self,
        request: Request<RemoveRosterHostRequest>,
    ) -> Result<Response<RemoveRosterHostResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("RemoveRosterHost", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let removed = self
            .host_roster
            .remove(&caller, &req.session_id, &req.host_id)
            .await?;
        Ok(Response::new(RemoveRosterHostResponse { removed }))
    }

    pub(crate) async fn put_host_launch_script_impl(
        &self,
        request: Request<PutHostLaunchScriptRequest>,
    ) -> Result<Response<PutHostLaunchScriptResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("PutHostLaunchScript", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let script = self
            .host_roster
            .put_launch_script(&caller, &req.session_id, &req.host_id, &req.name, &req.body)
            .await?;
        Ok(Response::new(PutHostLaunchScriptResponse {
            script: Some(script),
        }))
    }

    pub(crate) async fn get_host_launch_scripts_impl(
        &self,
        request: Request<GetHostLaunchScriptsRequest>,
    ) -> Result<Response<GetHostLaunchScriptsResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("GetHostLaunchScripts", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let scripts = self
            .host_roster
            .get_launch_scripts(&caller, &req.session_id, &req.host_id)
            .await?;
        Ok(Response::new(GetHostLaunchScriptsResponse { scripts }))
    }

    pub(crate) async fn get_host_launch_script_example_impl(
        &self,
        request: Request<GetHostLaunchScriptExampleRequest>,
    ) -> Result<Response<GetHostLaunchScriptExampleResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("GetHostLaunchScriptExample", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let (body, kind) = self
            .host_roster
            .launch_script_example(&caller, &req.session_id, &req.host_id)
            .await?;
        Ok(Response::new(GetHostLaunchScriptExampleResponse {
            body,
            kind: kind as i32,
        }))
    }

    pub(crate) async fn install_host_launch_scripts_impl(
        &self,
        request: Request<InstallHostLaunchScriptsRequest>,
    ) -> Result<Response<InstallHostLaunchScriptsResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("InstallHostLaunchScripts", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let (installed, probe_output) = self
            .host_roster
            .install_launch_scripts(&caller, &req.session_id, &req.host_id)
            .await?;
        Ok(Response::new(InstallHostLaunchScriptsResponse {
            installed,
            probe_output,
        }))
    }

    pub(crate) async fn probe_host_launch_scripts_impl(
        &self,
        request: Request<ProbeHostLaunchScriptsRequest>,
    ) -> Result<Response<ProbeHostLaunchScriptsResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("ProbeHostLaunchScripts", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let probe_output = self
            .host_roster
            .probe_launch_scripts(&caller, &req.session_id, &req.host_id)
            .await?;
        Ok(Response::new(ProbeHostLaunchScriptsResponse {
            probe_output,
        }))
    }

    pub(crate) async fn put_host_worktree_launch_script_impl(
        &self,
        request: Request<PutHostWorktreeLaunchScriptRequest>,
    ) -> Result<Response<PutHostWorktreeLaunchScriptResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer("PutHostWorktreeLaunchScript", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let (script, repo_key) = self
            .host_roster
            .put_worktree_launch_script(
                &caller,
                &req.session_id,
                &req.host_id,
                &req.repo,
                &req.name,
                &req.body,
            )
            .await?;
        Ok(Response::new(PutHostWorktreeLaunchScriptResponse {
            script: Some(script),
            repo_key,
        }))
    }

    pub(crate) async fn get_host_worktree_launch_scripts_impl(
        &self,
        request: Request<GetHostWorktreeLaunchScriptsRequest>,
    ) -> Result<Response<GetHostWorktreeLaunchScriptsResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        if let Some(answered) = self
            .rpc_served_by_peer(
                "GetHostWorktreeLaunchScripts",
                &req.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }

        let caller = self.roster_caller(&req.session_token)?;
        let (scripts, repo_key) = self
            .host_roster
            .get_worktree_launch_scripts(&caller, &req.session_id, &req.host_id, &req.repo)
            .await?;
        Ok(Response::new(GetHostWorktreeLaunchScriptsResponse {
            scripts,
            repo_key,
        }))
    }

    pub(crate) async fn get_host_disk_impl(
        &self,
        request: Request<GetHostDiskRequest>,
    ) -> Result<Response<GetHostDiskResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        // Disk figures are facts about one machine; the daemon named answers from its own data
        // dir, so a browser asking a peer never gets this host's filesystem under that host's name.
        if let Some(answered) = self
            .rpc_served_by_peer("GetHostDisk", &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }

        let _subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;

        // The data dir is where this daemon's state lives, so its filesystem is the one whose free
        // space matters; without one configured, measure the working directory instead of refusing.
        let path = match self.config.tddy_data_dir.clone() {
            Some(dir) => dir,
            None => std::env::current_dir()
                .map_err(|e| Status::internal(format!("resolve working directory: {e}")))?,
        };
        let probe = self.filesystem_space.as_ref().ok_or_else(|| {
            Status::failed_precondition("no filesystem space probe is wired into this daemon")
        })?;
        let space = probe.local_filesystem_space(&path).ok_or_else(|| {
            Status::internal(format!("measure the filesystem holding {}", path.display()))
        })?;
        let observed_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0);
        Ok(Response::new(GetHostDiskResponse {
            disk: Some(HostDisk {
                free_bytes: space.free_bytes,
                total_bytes: space.total_bytes,
                low: tddy_worktree_service_api::api::filesystem_space::free_space_is_low(
                    space.free_bytes,
                ),
                observed_unix_ms,
            }),
        }))
    }
}
