use crate::split_forward_stream::{forward_split_start, CodebaseStartTask};
use crate::split_start::SplitStartFailure;
use tokio_util::sync::CancellationToken;

use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;
use tddy_session_agents::agent_roster;

use uuid::Uuid;

use tddy_rpc::Status;

use tddy_service_interface::proto::session::start_phase::Step as StartStep;
use tddy_service_interface::proto::session::StartSessionResponse;

use tddy_rpc::Response;

use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

use crate::split_ports::SplitSessions;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

impl SplitSessions {
    /// Start a **split** session: the agent runs here, its worktree lives on `codebase_instance_id`.
    ///
    /// The codebase daemon creates a `workspace` session holding the worktree; this daemon spawns the
    /// agent with no repository on disk and wires it to that worktree through `mcp__tddy-tools__*`
    /// over LiveKit (`docs/ft/daemon/remote-managed-worktree.md`).
    ///
    /// Atomic by construction: everything that can be resolved locally is resolved *before* the peer
    /// is asked to create anything, and any failure after it has done so tears its session back down.
    /// A half-built split session would strand a worktree on a host with no session left to reclaim
    /// it.
    pub async fn start_split_claude_cli_session(
        &self,
        os_user: &str,
        codebase_instance_id: &str,
        req: &StartSessionRequest,
        progress: &AttachmentProgressSink,
        cancel: &CancellationToken,
    ) -> Result<Response<StartSessionResponse>, Status> {
        // These two ask for work that only exists on the daemon running the *agent*, which a split
        // session has no repository on. A recipe's tooling runs that host's own `transition`, and a
        // sandboxed spawn jails that host's filesystem; neither is a read another host could serve.
        // Refused rather than silently dropped, because a session that came up without its recipe
        // looks exactly like the session that was asked for.
        if !req.recipe.trim().is_empty() {
            return Err(Status::invalid_argument(
                    "a workflow recipe needs a repository on the daemon running the agent; it cannot be combined with codebase_daemon_instance_id",
                ));
        }
        // `specialized_agents` and `semantic_index` are *not* refused: neither depends on where the
        // codebase lives. An index indexes a worktree, and the one that counts is the codebase
        // host's, so that host builds it. An agent is placeable on any host — co-located with the
        // authoritative worktree it reads that worktree directly, anywhere else it reads a clone the
        // session worktree sync keeps current — so a split placement only decides which host the
        // roster and the clones end up on, which is the codebase host either way.
        //
        // Resolved here for the references naming *this* daemon, before the peer is asked for
        // anything: those are a request error only this host can see, and refusing one after the
        // codebase host had cut a worktree would mean tearing one down to report a typo. References
        // naming another host are resolved by the daemon that holds the roster, from that host's own
        // view of the common room.
        self.agent_roster
            .resolve_specialized_agent_defs(&req.specialized_agents)
            .await?;

        let slot = self.peer_routing.common_room_slot("StartSession")?.clone();

        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let session_id = Uuid::now_v7().to_string();

        // The workspace session's id is chosen *here*, before the peer is asked for anything, and
        // travels in the request. Letting the peer name it would make the answer the only way to
        // learn the id — so a forward that errors or times out while the peer goes on building
        // would leave a worktree on that host with nothing pointing at it and no way to name it in
        // a teardown. This is what makes the failure atomic rather than merely usually atomic.
        let codebase_session_id = Uuid::now_v7().to_string();

        // Resolved before the peer is contacted: a room the split-room port cannot issue a join for
        // means the agent could never reach its checkout, so nothing should be created for it. The
        // room is *this* session's and is hosted here — this daemon runs the agent, so it is the
        // session's facilitating daemon whether or not the repo turns out to live somewhere else.
        let room = crate::split_session::SplitAgentRoom::issued_by(
            self.split_rooms.as_ref(),
            &self.config,
            &session_id,
        )?;

        let workspace_req = agent_roster::workspace_start_request(
            req,
            &local_instance_id_for_config(&self.config),
            &session_id,
            &codebase_session_id,
        )?;
        let half = CodebaseHalf {
            room: &slot,
            instance_id: codebase_instance_id,
            session_id: &codebase_session_id,
            session_token: &req.session_token,
            task: CodebaseStartTask::default(),
        };
        // Cancelling this start cancels the codebase host's half too: it is that host's task that
        // is cutting the worktree, and it does not know this daemon's task was cancelled.
        let forwarded = tokio::select! {
            forwarded = forward_split_start(
                &slot,
                codebase_instance_id,
                &workspace_req,
                progress,
                &half.task,
            ) => forwarded,
            () = cancel.cancelled() => return Err(self.cancel_codebase_half(&half).await),
        };
        let workspace = match forwarded {
            Ok(workspace) => workspace,
            Err(failure) => {
                // The peer may have created the session and its worktree, may have failed part-way
                // through, or may never have started — none of which this side can distinguish. The
                // teardown covers all three, because the id was ours to begin with.
                self.tear_down_codebase_session(
                    &slot,
                    codebase_instance_id,
                    &codebase_session_id,
                    &req.session_token,
                    SplitStartFailure::from_forward_failure(&failure),
                )
                .await;
                return Err(failure.into_status());
            }
        };
        // A branch another session owns is reported, not created: the peer built nothing, so the
        // conflict travels back to the caller as it would for a co-located start.
        if workspace.branch_conflict.is_some() {
            return Ok(Response::new(workspace));
        }
        let created_session_id = workspace.session_id.trim();
        if created_session_id.is_empty() {
            return Err(Status::internal(format!(
                    "daemon {codebase_instance_id} answered StartSession with no session id; the worktree's placement cannot be recorded"
                )));
        }
        if created_session_id != codebase_session_id {
            // A peer that ignored `requested_session_id` cannot give the guarantee above: the next
            // forward it serves slowly would orphan its worktree. Refused rather than accepted with
            // a warning, and the session it did create is torn down under the id it reported.
            self.tear_down_codebase_session(
                &slot,
                codebase_instance_id,
                created_session_id,
                &req.session_token,
                SplitStartFailure::PeerAnswered,
            )
            .await;
            return Err(Status::internal(format!(
                    "daemon {codebase_instance_id} created workspace session {created_session_id:?} instead of the requested {codebase_session_id:?}; it does not honour requested_session_id, so a split session's worktree could not be reclaimed after a failed start"
                )));
        }
        // Nothing about the peer's LiveKit fields is checked here any more: a codebase daemon hosts
        // no room. It holds a checkout and answers `GetWorktreeSnapshot` and tool calls about it,
        // both of which this daemon reaches over the peer routing it already uses.
        // No agent is spawned for a start that was cancelled while the worktree was being finished.
        if cancel.is_cancelled() {
            return Err(self.cancel_codebase_half(&half).await);
        }
        progress.begin_phase(StartStep::Agent);
        let started = self
            .spawn_split_agent(
                &crate::svc_spawn_split_agent::SplitAgentStart {
                    os_user,
                    session_id: &session_id,
                    sessions_base: &sessions_base,
                    codebase_instance_id,
                    codebase_session_id: &codebase_session_id,
                },
                Some(&room),
                req,
                progress,
            )
            .await;

        if started.is_ok() {
            progress.end_phase(StartStep::Agent);
            // The started session watches its codebase host: its connection changes are its own
            // activity, its agent and its watchers both hearing them.
            self.watch_codebase_host(CodebaseHostSubscription {
                session_id: session_id.clone(),
                os_user: os_user.to_string(),
                project_id: req.project_id.clone(),
                label: self.session_label(os_user, &session_id),
                codebase_host: codebase_instance_id.to_string(),
            });
        } else {
            // The agent spawn is this daemon's own work: the peer already answered, and
            // whatever it built is there to be reclaimed.
            self.tear_down_codebase_session(
                &slot,
                codebase_instance_id,
                &codebase_session_id,
                &req.session_token,
                SplitStartFailure::PeerAnswered,
            )
            .await;
        }
        started
    }
}

/// The codebase host's half of one split start: where it runs, the workspace session it was asked
/// to create (under the id this daemon chose), and the task it reported running that start as.
struct CodebaseHalf<'a> {
    room: &'a tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom,
    instance_id: &'a str,
    session_id: &'a str,
    session_token: &'a str,
    task: CodebaseStartTask,
}

/// The status a cancelled split start ends with.
const START_CANCELLED: &str = "start cancelled";

impl SplitSessions {
    /// Stop the codebase host's half of a cancelled split start: its task is cancelled (it may be
    /// mid-clone or mid-cut), then the workspace session it was asked for is torn down under the id
    /// this daemon chose — whatever it had built, and even if it never reported a task. Returns the
    /// status the start ends with.
    async fn cancel_codebase_half(&self, half: &CodebaseHalf<'_>) -> Status {
        if let Some(started) = half.task.reported() {
            let asked = tddy_service_interface::proto::tasks::CancelTaskRequest {
                session_token: half.session_token.to_string(),
                task_id: started.task_id,
                daemon_instance_id: String::new(),
            };
            if let Err(status) = tddy_daemon_kernel_api::api::peer_calls::forward_cancel_task(
                half.room,
                half.instance_id,
                &asked,
            )
            .await
            {
                log::warn!(
                    "split start cancelled: daemon {} did not cancel its task: {status}",
                    half.instance_id
                );
            }
        }
        self.tear_down_codebase_session(
            half.room,
            half.instance_id,
            half.session_id,
            half.session_token,
            SplitStartFailure::PeerSilent,
        )
        .await;
        Status::cancelled(START_CANCELLED)
    }
}
