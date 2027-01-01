use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;

use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;

use std::{path::Path, sync::Arc};

use std::path::PathBuf;

use tddy_service_interface::proto::session_agents_svc::SessionAgentRoster;

use crate::peer_session_answer::peer_has_no_such_session;

use tddy_service_interface::proto::session::DeleteSessionRequest;

use crate::seed_codebase;
use crate::session_dir_lookup;
use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;

use tddy_service_interface::proto::session::StartSessionRequest;

use tddy_changeset_api::api::session_metadata::{
    read_session_metadata_on, SESSION_METADATA_FILENAME,
};
use tddy_rpc::Status;

use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

use crate::agent_host_callbacks::AgentRoster;

impl AgentRoster {
    /// Ask `daemon_instance_id` for the checkout this session's agents on it will read.
    ///
    /// The same `workspace`-session primitive a split placement uses, and for the same reasons: the
    /// peer knows how to provision a project by clone when it does not have one, how to cut a
    /// worktree for it, and how to report and delete it — and an operator sees the result as an
    /// ordinary session rather than as a directory the daemon made up.
    ///
    /// The placement carries this daemon's Connect-HTTP root (`facilitating_daemon_url`) so a peer
    /// that has never seen the project clones it from this daemon's `remote_git.RemoteGitService`
    /// rather than from its own peer fan-out — `git clone {facilitating_instance_id}:{project_id}`
    /// with `GIT_SSH_COMMAND=tddy-remote-git-repo`, the transport `tddy-session-sync` already uses
    /// (`docs/ft/daemon/remote-git-repo.md`). That closes the two cases the fan-out fails: a peer in
    /// this daemon's room that keeps no room of its own has nobody to ask, and a project whose
    /// `git_url` names a forge the peer cannot reach has nothing to clone (PRD AC37).
    pub(crate) async fn provision_agent_clone(
        &self,
        session_id: &str,
        codebase: &seed_codebase::SeedCodebase,
        daemon_instance_id: &str,
        codebase_session_id: &str,
        session_token: &str,
        progress: &AttachmentProgressSink,
    ) -> Result<(), Status> {
        let slot = self
            .peer_routing
            .common_room_slot("AttachSessionAgent")?
            .clone();
        // The room-admission handshake (PRD § "What attach does" step 3): the facilitating daemon
        // records the owning daemon in the per-session admission registry and mints the scoped,
        // short-TTL token it forwards along with the StartSession. The owning daemon joins
        // `session-{session_id}` with this token and nothing else, then runs the re-admit loop
        // against `session_admission.SessionAdmissionService/AdmitOwningDaemon` before it expires.
        // `None` (LiveKit not configured) falls back to the owning daemon self-minting — a recorded
        // deviation, never a silent one.
        let first_admission = room_access::mint_first_admission(
            &self.config,
            self.session_admissions.as_ref(),
            self.room_tokens.as_ref(),
            session_id,
            daemon_instance_id,
        )
        .unwrap_or_else(|| {
            log::warn!(
                "session {session_id}: facilitating daemon could not mint an admission token for \
                 owning daemon {daemon_instance_id}; the owning daemon will fall back to \
                 self-minting a room token (PRD § Deviations — no handshake)"
            );
            room_access::FirstAdmission::default()
        });
        let request = StartSessionRequest {
            session_token: session_token.to_string(),
            session_type: tddy_workflow::NO_AGENT_SESSION_TYPE.to_string(),
            project_id: codebase.project_id.clone(),
            // Empty: the peer holds this checkout itself and must not route the request onward.
            daemon_instance_id: String::new(),
            codebase_daemon_instance_id: String::new(),
            requested_session_id: codebase_session_id.to_string(),
            agent_clone: Some(
                tddy_service_interface::proto::session::AgentClonePlacement {
                    session_id: session_id.to_string(),
                    facilitating_daemon_instance_id: local_instance_id_for_config(&self.config),
                    facilitating_daemon_url: daemon_hook_urls::advertise_daemon_url(&self.config),
                    first_admission_token: first_admission.token,
                    first_admission_url: first_admission.url,
                    first_admission_room: first_admission.room,
                },
            ),
            ..StartSessionRequest::default()
        };
        // Relayed rather than deadline-bound: the peer clones and cuts the checkout while its stream
        // stays alive, and only a silent peer ends the forward. Giving up on a clock would error while
        // the peer is still cloning, leaving a checkout on a host nobody is watching.
        let answered = peer_calls::forward_start_session_relaying(
            &slot,
            daemon_instance_id,
            &request,
            &|event| progress.relay(event),
        )
        .await
        .map_err(peer_calls::ForwardedStartFailure::into_status)?;
        let created = answered.session_id.trim();
        if created != codebase_session_id {
            // A peer that ignored `requested_session_id` cannot give the guarantee above, so what it
            // did create is torn down under the id it reported and the clone fails.
            self.delete_clone_on_peer(daemon_instance_id, created, session_token)
                .await;
            return Err(Status::internal(format!(
                "daemon {daemon_instance_id} created workspace session {created:?} instead of the \
                 requested {codebase_session_id:?}; it does not honour requested_session_id, so \
                 this clone could not be reclaimed after a failed attach"
            )));
        }
        // Nothing is marked READY here. The peer joins the session room and restores the checkout
        // from the session's WIP ref after it has answered, and only it can say when that is done —
        // so it reports (`ReportAgentCloneState`) and this daemon waits to be told. Marking readiness
        // from the side that cannot see the checkout is how a prompt gets served from an empty tree.
        log::info!(
            "AttachSessionAgent: daemon {daemon_instance_id} is building session {session_id}'s \
             clone as workspace session {codebase_session_id}"
        );
        Ok(())
    }

    /// Delete a clone's `workspace` session on the daemon holding it.
    ///
    /// Used only to unwind a failed provisioning, where the caller already has the more useful error
    /// to return — so a teardown failure names the orphan in the log rather than replacing it.
    pub(crate) async fn delete_clone_on_peer(
        &self,
        daemon_instance_id: &str,
        codebase_session_id: &str,
        session_token: &str,
    ) {
        let Ok(slot) = self.peer_routing.common_room_slot("AttachSessionAgent") else {
            log::error!(
                "could not reach the common room to delete workspace session \
                 {codebase_session_id} on daemon {daemon_instance_id}; its checkout is orphaned there"
            );
            return;
        };
        match peer_calls::forward_delete_session(
            slot,
            daemon_instance_id,
            &DeleteSessionRequest {
                session_token: session_token.to_string(),
                session_id: codebase_session_id.to_string(),
            },
        )
        .await
        {
            Ok(_) => log::info!(
                "deleted workspace session {codebase_session_id} on daemon {daemon_instance_id}"
            ),
            Err(e) if peer_has_no_such_session(&e) => log::info!(
                "daemon {daemon_instance_id} no longer has workspace session \
                 {codebase_session_id} ({e}); it was already torn down"
            ),
            Err(e) => log::error!(
                "could not delete workspace session {codebase_session_id} on daemon \
                 {daemon_instance_id} ({e}); its checkout is orphaned there"
            ),
        }
    }

    /// Tear down the clone `daemon_instance_id` holds for this session.
    ///
    /// Follows the discipline `docs/ft/daemon/remote-managed-worktree.md` § Teardown established:
    /// the peer answering **"no such session" is success** — the clone is an ordinary listable
    /// session an operator may have deleted directly, and treating that as an error would make the
    /// agent permanently undetachable, with a message naming a checkout that no longer exists. Only
    /// *unreachable or failed* refuses, naming the checkout left behind.
    ///
    /// The refusals say nothing about what the caller has already changed locally, because the two
    /// callers differ: `DetachSessionAgent` has removed and persisted the entry before it gets here,
    /// while `DeleteSession` has deleted nothing yet and is refused outright. Each adds that half
    /// itself.
    pub async fn tear_down_agent_clone(
        &self,
        session_id: &str,
        daemon_instance_id: &str,
        codebase_session_id: &str,
        session_token: &str,
    ) -> Result<(), Status> {
        let slot = self.peer_routing.common_room_slot("DetachSessionAgent")?;
        // Being *configured* for a common room is not being in one, and the two failures are
        // indistinguishable from their status codes alone: a forward attempted with no room fails
        // locally with `failed_precondition`, exactly as a peer that does not have the session does.
        // Without this check a momentary disconnect would read as "already torn down".
        if !slot.is_connected().await {
            return Err(Status::failed_precondition(format!(
                "cannot reach the common room to delete session {session_id}'s clone \
                 {codebase_session_id} on daemon {daemon_instance_id}, so its checkout is still \
                 there; delete workspace session {codebase_session_id} on {daemon_instance_id} once \
                 the daemons can see each other"
            )));
        }
        match peer_calls::forward_delete_session(
            slot,
            daemon_instance_id,
            &DeleteSessionRequest {
                session_token: session_token.to_string(),
                session_id: codebase_session_id.to_string(),
            },
        )
        .await
        {
            Ok(_) => log::info!(
                "deleted session {session_id}'s clone {codebase_session_id} on daemon \
                 {daemon_instance_id}"
            ),
            Err(e) if peer_has_no_such_session(&e) => log::info!(
                "daemon {daemon_instance_id} no longer has session {session_id}'s clone \
                 {codebase_session_id} ({e}); it was already torn down, so the detach continues"
            ),
            Err(e) => {
                return Err(Status::internal(format!(
                    "could not delete session {session_id}'s clone {codebase_session_id} on daemon \
                     {daemon_instance_id} ({e}); its checkout is left behind there — delete \
                     workspace session {codebase_session_id} on {daemon_instance_id} directly"
                )))
            }
        }
        self.session_agent_clones
            .forget(session_id, daemon_instance_id);
        // The admission this clone's owning daemon held is gone with it: a later `AdmitOwningDaemon`
        // call from that daemon (its mirror's re-admit loop, or a stale retry) must now refuse, and
        // the only way it can refuse is if the registry no longer lists the daemon as admitted. This
        // is the revocation half of the handshake (PRD § "What attach does" step 3) — the detach
        // path. The session-delete path revokes every admitted daemon at once via
        // `revoke_all_for_session`.
        let revoked = self
            .session_admissions
            .revoke(session_id, daemon_instance_id);
        if revoked {
            log::info!(
                "revoked admission for daemon {daemon_instance_id} to session {session_id} \
                 (last agent detached)"
            );
        }
        self.forget_the_torn_down_clone(session_id, daemon_instance_id, codebase_session_id)
            .await
    }

    /// Take a torn-down clone out of the session's record (`.session.yaml agents[]`): every agent
    /// reading it goes with it. Left there, every later close or delete would try to tear down a
    /// clone that is gone — refused for good whenever the common room is down. A session with no
    /// record names no clone to forget; one already forgotten (a detach) writes nothing.
    async fn forget_the_torn_down_clone(
        &self,
        session_id: &str,
        daemon_instance_id: &str,
        codebase_session_id: &str,
    ) -> Result<(), Status> {
        let session_dir = session_dir_lookup::session_dir_for(&self.tddy_data_dir, session_id)?;
        if !records_a_session_on(&*self.fs, &session_dir)? {
            return Ok(());
        }
        let forgot = self
            .session_agent_rosters
            .forget_clone(
                session_id,
                &session_dir,
                daemon_instance_id,
                codebase_session_id,
            )
            .map_err(|refusal| {
                Status::internal(format!(
                    "session {session_id}'s clone {codebase_session_id} on daemon \
                     {daemon_instance_id} was torn down, but its record still names it: {}",
                    refusal.message()
                ))
            })?;
        if forgot {
            self.publish_roster_change(session_id, &session_dir).await;
        }
        Ok(())
    }

    /// Refuses, as [`Self::tear_down_every_agent_clone`] would, the delete of a session with a
    /// recorded clone while this daemon has no common room configured or joined — read-only, so
    /// `DeleteSession` can refuse before it tears anything down (`#agent-tools 30/32`).
    pub async fn refuse_an_unreachable_clone_host(&self, session_id: &str) -> Result<(), Status> {
        let clones = self.every_agent_clone_of(session_id)?;
        let Some((daemon_instance_id, codebase_session)) = clones.into_iter().next() else {
            return Ok(());
        };
        let reachable = match self.peer_routing.common_room_slot("DeleteSession") {
            Ok(slot) => slot.is_connected().await,
            Err(_) => false,
        };
        if reachable {
            return Ok(());
        }
        Err(Status::failed_precondition(format!(
            "cannot reach the common room to delete session {session_id}'s clone \
             {codebase_session} on daemon {daemon_instance_id}, so its checkout is still \
             there; delete workspace session {codebase_session} on {daemon_instance_id} once \
             the daemons can see each other"
        )))
    }

    /// Delete every clone a session created, on every host that built one.
    ///
    /// Called by `DeleteSession`. One failure fails the deletion naming the orphan, for the same
    /// reason a split session's paired workspace does: a delete that succeeded locally while a
    /// checkout survived on another host is exactly the silent leak the pairing exists to prevent.
    pub async fn tear_down_every_agent_clone(
        &self,
        session_id: &str,
        session_token: &str,
    ) -> Result<(), Status> {
        for (daemon_instance_id, codebase_session_id) in self.every_agent_clone_of(session_id)? {
            self.tear_down_agent_clone(
                session_id,
                &daemon_instance_id,
                &codebase_session_id,
                session_token,
            )
            .await?;
        }
        Ok(())
    }

    /// Every clone `session_id`'s roster created — `(owning daemon, the workspace session holding
    /// the clone there)` — from the clone store **and** the session's `.session.yaml` `agents[]`.
    ///
    /// The store is in memory, so after a daemon restart it knows none of the clones built before
    /// it; the record persists each one (`codebase_session_id`), and is read for exactly that. A
    /// record that is there but cannot be read is the error: the clones it names would leak.
    pub fn every_agent_clone_of(&self, session_id: &str) -> Result<Vec<(String, String)>, Status> {
        let mut clones: Vec<(String, String)> = self
            .session_agent_clones
            .for_session(session_id)
            .into_iter()
            .map(|(daemon_instance_id, clone)| (daemon_instance_id, clone.codebase_session_id))
            .chain(self.recorded_agent_clones_of(session_id)?)
            .collect();
        clones.sort();
        clones.dedup();
        Ok(clones)
    }

    /// The clones `session_id`'s `.session.yaml` records. A session with no record on this daemon
    /// (no directory, or no `.session.yaml` in it) records none; one that cannot be read is the
    /// error.
    fn recorded_agent_clones_of(&self, session_id: &str) -> Result<Vec<(String, String)>, Status> {
        let session_dir = session_dir_lookup::session_dir_for(&self.tddy_data_dir, session_id)?;
        if !records_a_session_on(&*self.fs, &session_dir)? {
            return Ok(Vec::new());
        }
        let metadata = read_session_metadata_on(&*self.fs, &session_dir).map_err(|error| {
            Status::internal(format!(
                "the record of session {session_id} cannot be read, so the agent clones it names \
                 are unknown: {error}"
            ))
        })?;
        Ok(metadata
            .agents
            .into_iter()
            .filter_map(|agent| {
                let codebase_session_id = agent
                    .codebase_session_id
                    .filter(|id| !id.trim().is_empty())?;
                Some((agent.daemon_instance_id, codebase_session_id))
            })
            .collect())
    }

    /// Push the session's current roster to its `StreamSessionAgents` subscribers and to its room.
    ///
    /// Best-effort on the room and loud on the stream: a subscriber that cannot be reached is a
    /// consumer running on a stale roster, which is the failure this whole feature exists to
    /// prevent, while a room that is not open is the ordinary state of a session whose daemon has
    /// no LiveKit configuration.
    pub(crate) async fn publish_roster_change(&self, session_id: &str, session_dir: &Path) {
        if let Err(e) = self
            .session_agent_rosters
            .republish(session_id, session_dir)
        {
            log::warn!(
                "could not republish session {session_id}'s roster to its subscribers: {}",
                e.message()
            );
            return;
        }
        let Ok(roster) = self.session_agent_rosters.snapshot(session_id, session_dir) else {
            return;
        };
        self.broadcast_roster(session_id, &roster).await;
    }

    /// Broadcast one roster snapshot on the session room's `session.agents` topic.
    ///
    /// Published once, to the whole room, with no `destination_identities` — the same broadcast
    /// discipline `worktree.activity` follows. Every frame is a whole snapshot that every
    /// participant of the session is entitled to, and addressing it would mean the publisher
    /// deciding who is interested, which it cannot know: a browser tab or a newly admitted owning
    /// daemon joins at any time.
    pub async fn broadcast_roster(&self, session_id: &str, roster: &SessionAgentRoster) {
        roster_broadcast::broadcast_roster_through(
            self.room_broadcast.as_ref(),
            session_id,
            roster,
        );
    }

    /// The identities currently joined to a session's room, as the room server reports them.
    ///
    /// Read from the server API rather than from this daemon's own connection: the question is who
    /// is in the room, and only the server can answer it for participants this daemon did not admit.
    pub async fn session_room_participant_identities(
        &self,
        session_id: &str,
    ) -> Result<Vec<String>, Status> {
        let room_name = session_room_name(session_id);
        session_room_participants::session_room_participant_identities(
            session_id,
            room_name,
            self.room_directory.as_ref(),
        )
        .await
    }

    /// Where the checkout serving `agent_id` is, on the daemon that owns it.
    ///
    /// Reported by that daemon rather than derived here: this daemon does not have the filesystem
    /// the path names, and a path it computed would describe a directory nobody created.
    pub async fn agent_clone_worktree_path(
        &self,
        session_id: &str,
        agent_id: &str,
    ) -> Result<PathBuf, Status> {
        let clone = self.agent_clone_for(session_id, agent_id)?;
        agent_clone_worktree::agent_clone_worktree_path(session_id, agent_id, clone)
    }

    /// Every reconcile the daemon owning `agent_id` has reported for this session's clone.
    ///
    /// A reconcile is never silent: a mirror that repairs itself without saying so hides a real
    /// fault, which here is a second writer nobody knows about.
    pub async fn agent_clone_divergences(
        &self,
        session_id: &str,
        agent_id: &str,
    ) -> Result<Vec<String>, Status> {
        Ok(self.agent_clone_for(session_id, agent_id)?.divergences)
    }

    /// The clone serving `agent_id`, found through the roster entry that names its owning daemon.
    pub(crate) fn agent_clone_for(
        &self,
        session_id: &str,
        agent_id: &str,
    ) -> Result<crate::session_agent_clone::AgentClone, Status> {
        let session_dir = session_dir_lookup::session_dir_for(&self.tddy_data_dir, session_id)?;
        let state = self.state();
        agent_clone_lookup::agent_clone_for(session_id, agent_id, session_dir, state)
    }

    /// [`LocalExecTools::hosted_clone_for`](super::LocalExecTools::hosted_clone_for) over this
    /// host's hosted clones.
    pub fn hosted_clone_for(
        &self,
        session_id: &str,
    ) -> Option<Arc<crate::session_agent_clone::HostedClone>> {
        self.host.hosted_clone_for(session_id)
    }

    /// [`LocalExecTools::run_hosted_clone_tool`](super::LocalExecTools::run_hosted_clone_tool) —
    /// the read/write split — over this host's task registry.
    pub(crate) async fn run_hosted_clone_tool(
        &self,
        req: &ExecuteToolRequest,
        clone: &crate::session_agent_clone::HostedClone,
    ) -> ExecuteToolResponse {
        self.host.run_hosted_clone_tool(req, clone).await
    }
}

use crate::room_access;
use crate::roster_broadcast;
use tddy_daemon_kernel_api::api::peer_calls;
use tddy_daemon_kernel_api::api::peer_forwarding::session_room_name;

use crate::session_room_participants;

use crate::agent_clone_worktree;

use crate::agent_clone_lookup;
use tddy_daemon_kernel_config::daemon_hook_urls;

#[cfg(test)]
#[path = "svc_provision_agent_clone/clone_host_precheck_tests.rs"]
pub(crate) mod clone_host_precheck_tests;

/// Whether `session_dir` holds a session's record (`.session.yaml`). Only "no such file" is none: a
/// record that cannot be looked at is the error.
pub fn records_a_session_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<bool, Status> {
    let record = session_dir.join(SESSION_METADATA_FILENAME);
    // `metadata`, not `metadata_follow`: what matters is the record itself, as before.
    match fs.metadata(&record) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(Status::internal(format!(
            "{} cannot be looked at: {error}",
            record.display()
        ))),
    }
}
