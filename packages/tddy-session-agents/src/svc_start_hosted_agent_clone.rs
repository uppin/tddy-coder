use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;

use tddy_service_interface::proto::session_agents_svc::OpenAgentConversationRequest;

use std::{path::Path, sync::Arc};

use crate::agent_roster;
use crate::peer_session_answer;
use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;

use tddy_changeset_api::api::session_agent::{
    AgentId, AgentKindRecord, AgentPlacementRecord, SessionAgentRecord,
};
use tddy_discovery_api::api::subagent::{ModelLoop, WorktreeSyncPort};
use tddy_rpc::Status;

use crate::agent_host_callbacks::AgentRoster;

/// The system prompt one conversation opens under: the caller's override where it sent one, the
/// def's own where it did not.
///
/// The override replaces the def's prompt rather than appending to it — the model is never left
/// weighing two sets of instructions — and the def is left untouched, so the next conversation
/// opened from it gets its prompt back.
///
/// A blank override is refused through [`tddy_discovery_api::api::subagent::refuse_blank_system_prompt`],
/// the same rule the local registry and the in-jail client apply, so a caller meets one answer
/// whichever host ends up running its agent.
fn conversation_system_prompt(
    override_prompt: Option<&str>,
    def_prompt: &Option<String>,
) -> Result<Option<String>, Status> {
    tddy_discovery_api::api::subagent::refuse_blank_system_prompt(override_prompt)
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
    Ok(override_prompt
        .map(str::to_string)
        .or_else(|| def_prompt.clone()))
}

impl AgentRoster {
    /// Turn a freshly created `workspace` checkout into a live mirror of the facilitating daemon's
    /// session.
    ///
    /// Spawned rather than awaited: the caller is the facilitating daemon's forwarded
    /// `StartSession`, and holding that open while this joins a room and restores a whole worktree
    /// would push it past a deadline that is already generous for a `git clone`. The mirror reports
    /// its own readiness afterwards (`ReportAgentCloneState`), which is the only account of it that
    /// can be trusted — nothing on the facilitating daemon can see this checkout.
    pub async fn start_hosted_agent_clone(
        &self,
        placement: &tddy_service_interface::proto::session::AgentClonePlacement,
        sessions_base: &Path,
        codebase_session_id: &str,
        project_id: &str,
        session_token: &str,
    ) -> Result<(), Status> {
        let session_id = placement.session_id.trim();
        let facilitating = placement.facilitating_daemon_instance_id.trim();
        if session_id.is_empty() || facilitating.is_empty() {
            return Err(Status::invalid_argument(
                "agent_clone must name both the session it mirrors and the daemon facilitating it; \
                 half a placement names a room to join with nobody in it to address",
            ));
        }
        let url = crate::room_access::room_server_url(&self.config).map_err(|e| {
            Status::failed_precondition(format!(
                "this daemon cannot hold an agent clone: {}",
                e.message
            ))
        })?;
        let worktree_path = crate::peer_session_answer::resolve_worktree_root_for_session(
            &*self.fs,
            sessions_base,
            codebase_session_id,
        )?;
        // The repository the checkout was cut from, which is where its WIP ref is fetched from.
        let projects_dir = self
            .user_dirs
            .projects_path_for_user(
                &self
                    .config
                    .os_user_for_github(&self.session_github_user(session_token)?)
                    .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?,
                Some(&self.tddy_data_dir),
            )
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let state = self.state();
        let git = (self.git)().map_err(|e| Status::internal(e.to_string()))?;
        hosted_clone_start::start_hosted_agent_clone(
            git,
            placement,
            codebase_session_id,
            project_id,
            session_token,
            session_id,
            facilitating,
            url,
            worktree_path,
            projects_dir,
            state,
        )
    }

    /// Refuse a prompt to an agent whose checkout is not ready to serve reads, naming the state.
    ///
    /// Queuing it would make a 90-second `git clone` look like a hung agent, and serving it would
    /// read an empty checkout and report "not found" for a file that is simply not there yet
    /// (PRD AC33).
    pub fn refuse_unready_clone(
        &self,
        session_id: &str,
        record: &SessionAgentRecord,
    ) -> Result<(), Status> {
        let clone = self
            .session_agent_clones
            .get(session_id, &record.daemon_instance_id);
        clone_readiness::refuse_unready_clone(session_id, record, clone)
    }

    /// Refuse to address an owning daemon that is no longer in the common room.
    ///
    /// Named rather than left to a forward deadline: an agent on a departed daemon must fail *its
    /// own* prompts with an error naming that daemon, while the rest of the roster keeps working
    /// (PRD AC35). Waiting out `PEER_FORWARD_TIMEOUT` reaches the same answer thirty seconds later
    /// and tells the operator only that something timed out.
    pub async fn refuse_departed_daemon(&self, daemon_instance_id: &str) -> Result<(), Status> {
        let eligible = self.peer_routing.eligible_instance_ids();
        departed_daemon::refuse_departed_daemon(daemon_instance_id, eligible)
    }

    /// Ask the owning daemon to open the conversation on its side, under the id this daemon minted.
    ///
    /// The id travels rather than being minted there, so a forward that times out still leaves this
    /// daemon able to name — and therefore cancel — whatever the peer opened.
    pub async fn forward_open_agent_conversation(
        &self,
        req: &OpenAgentConversationRequest,
        owner: &str,
        conversation_id: &str,
    ) -> Result<(), Status> {
        let slot = self
            .peer_routing
            .common_room_slot("OpenAgentConversation")?;
        conversation_open_forward::forward_open_agent_conversation(
            req,
            owner,
            conversation_id,
            slot,
        )
        .await
    }

    /// A turn loop for an agent this daemon resolves and serves from the session's own worktree —
    /// or, for a `clone`-placed agent, from the conversation's own worktree (see
    /// [`crate::clone_placement`]).
    ///
    /// `system_prompt` replaces the def's own for this conversation alone — see
    /// [`conversation_system_prompt`]; `None` leaves the def's in place.
    pub async fn open_local_agent_session(
        &self,
        session_id: &str,
        conversation_id: &str,
        session_dir: &Path,
        record: &SessionAgentRecord,
        session_token: &str,
        system_prompt: Option<&str>,
    ) -> Result<Box<dyn tddy_discovery_api::api::subagent::SubagentSession>, Status> {
        if record.kind == AgentKindRecord::CodingAgent {
            return self
                .open_coding_agent_session(
                    session_id,
                    conversation_id,
                    session_dir,
                    record,
                    session_token,
                    system_prompt,
                )
                .await;
        }
        let github_user = self.session_github_user(session_token)?;
        // Through the spawn resolver rather than the listing one: a registry assistant's def comes
        // back carrying its provider's credential there, and a session opened without one comes up
        // "successfully" and 401s on every model call.
        let def = self
            .agent_def_for_spawn(&record.name, &github_user)
            .await?
            .ok_or_else(|| {
                Status::invalid_argument(format!(
                    "agent '{}' resolves to no def on this daemon any more",
                    record.agent_id
                ))
            })?;
        let system_prompt = conversation_system_prompt(system_prompt, &def.system_prompt)?;
        // Asked for before the worktree is cut, so a refused open leaves nothing behind.
        let loops = self.model_loops()?;
        // A clone's conversation gets its worktree now, and its exec tools run there; a shared one
        // works on the session worktree directly, as it always has.
        let clone = match record.placement {
            AgentPlacementRecord::Shared => None,
            AgentPlacementRecord::Clone => Some(
                crate::clone_placement::open_session_clone(
                    self.conversation_worktree_source()?,
                    &(self.git)().map_err(|e| Status::internal(e.to_string()))?,
                    &self.fs,
                    session_id,
                    conversation_id,
                    session_dir,
                    &record.agent_id,
                )
                .await?,
            ),
        };
        let codebase = match clone {
            Some(_) => self.local_agent_codebase_access_in(
                session_id,
                session_dir,
                &record.agent_id,
                session_token,
                conversation_id,
            ),
            None => self.local_agent_codebase_access(
                session_id,
                session_dir,
                &record.agent_id,
                session_token,
            ),
        };
        // The turn-start sync goes through the port the loop asks before every turn, so the caller's
        // files come in and the model is told what changed.
        let worktree_sync = clone.map(|worktree| {
            Arc::new(crate::clone_placement::ConversationWorktreeSync::new(
                worktree,
            )) as Arc<dyn WorktreeSyncPort>
        });
        Ok(loops.open(ModelLoop {
            base_url: def.base_url.clone(),
            model: def.model.clone(),
            api_key: def.api_key.clone(),
            max_turns: def.max_turns,
            access: codebase,
            system_prompt,
            tools: def.tools.clone(),
            worktree_sync,
        }))
    }

    /// A turn loop for an agent **this** daemon owns, reading the clone it holds for another
    /// daemon's session.
    ///
    /// Takes the same override as [`Self::open_local_agent_session`], for the same reason: the
    /// caller opening the conversation chose it, and which host happens to hold the checkout is
    /// not something it can see.
    pub async fn open_owned_agent_session(
        &self,
        agent_id: &str,
        clone: &Arc<crate::session_agent_clone::HostedClone>,
        system_prompt: Option<&str>,
    ) -> Result<Box<dyn tddy_discovery_api::api::subagent::SubagentSession>, Status> {
        let id = AgentId::parse(agent_id).map_err(|e| Status::invalid_argument(e.to_string()))?;
        let local_instance_id = local_instance_id_for_config(&self.config);
        if id.daemon_instance_id != local_instance_id {
            return Err(Status::invalid_argument(format!(
                "agent '{agent_id}' is owned by daemon '{}', not by this one ('{local_instance_id}')",
                id.daemon_instance_id
            )));
        }
        let def = self
            .resolvable_agent_defs()
            .await?
            .into_iter()
            .find(|d| d.name == id.name)
            .ok_or_else(|| {
                Status::invalid_argument(format!(
                    "agent '{agent_id}' resolves to no def on daemon '{local_instance_id}'"
                ))
            })?;
        Ok(self.model_loops()?.open(ModelLoop {
            base_url: def.base_url.clone(),
            model: def.model.clone(),
            api_key: def.api_key.clone(),
            max_turns: def.max_turns,
            access: self.owned_agent_codebase_access(clone),
            system_prompt: conversation_system_prompt(system_prompt, &def.system_prompt)?,
            tools: def.tools.clone(),
            worktree_sync: None,
        }))
    }

    /// How an agent this daemon owns reaches files: reads from its clone, mutations proxied.
    ///
    /// Managed rather than [`CodebaseAccess::Local`] even though the checkout is on this host: the
    /// tool engine is what confines a path to the worktree, and a loop given direct filesystem
    /// access would be one YAML field away from writing anywhere this daemon can.
    pub(crate) fn owned_agent_codebase_access(
        &self,
        clone: &Arc<crate::session_agent_clone::HostedClone>,
    ) -> tddy_discovery_api::api::subagent::CodebaseAccess {
        let service = self.clone();
        let clone = Arc::clone(clone);
        tddy_discovery_api::api::subagent::CodebaseAccess::managed(move |tool_name, args| {
            let service = service.clone();
            let clone = Arc::clone(&clone);
            Box::pin(async move {
                let request = ExecuteToolRequest {
                    session_token: String::new(),
                    session_id: clone.session_id.clone(),
                    daemon_instance_id: String::new(),
                    tool_name,
                    args_json: args.to_string(),
                    conversation_id: String::new(),
                };
                agent_roster::dispatch_envelope(
                    service.run_hosted_clone_tool(&request, &clone).await,
                )
            })
        })
    }

    /// How an agent this daemon serves locally reaches files: the session's own worktree, through
    /// the same tool engine every other exec-tool caller goes through.
    pub fn local_agent_codebase_access(
        &self,
        session_id: &str,
        session_dir: &Path,
        agent_id: &str,
        session_token: &str,
    ) -> tddy_discovery_api::api::subagent::CodebaseAccess {
        self.local_agent_codebase_access_in(session_id, session_dir, agent_id, session_token, "")
    }

    /// [`Self::local_agent_codebase_access`] for a conversation that works on a worktree of its own:
    /// the tool engine runs its mutating calls there and commits each one (`open_call`, then `finish`),
    /// which the empty `conversation_id` of the session's own worktree never does.
    pub(crate) fn local_agent_codebase_access_in(
        &self,
        session_id: &str,
        session_dir: &Path,
        agent_id: &str,
        session_token: &str,
        conversation_id: &str,
    ) -> tddy_discovery_api::api::subagent::CodebaseAccess {
        let service = self.clone();
        let session_token = session_token.to_string();
        let session_id = session_id.to_string();
        let session_dir = session_dir.to_path_buf();
        let agent_id = agent_id.to_string();
        let conversation_id = conversation_id.to_string();
        tddy_discovery_api::api::subagent::CodebaseAccess::managed(move |tool_name, args| {
            let service = service.clone();
            let session_token = session_token.clone();
            let session_id = session_id.clone();
            let session_dir = session_dir.clone();
            let agent_id = agent_id.clone();
            let conversation_id = conversation_id.clone();
            Box::pin(async move {
                // This dispatch is the only place this daemon sees the agent's own loop enter a
                // tool call, so it is the only place EXECUTING_TOOL can be told from RUNNING.
                service.note_agent_activity(
                    &session_id,
                    &session_dir,
                    &agent_id,
                    crate::session_agent_status::ManagedAgentState::ExecutingTool,
                    crate::session_agent_status::tool_call_summary(&tool_name, &args),
                );
                let request = ExecuteToolRequest {
                    session_token,
                    session_id: session_id.clone(),
                    daemon_instance_id: String::new(),
                    tool_name,
                    args_json: args.to_string(),
                    conversation_id,
                };
                let answer = match peer_session_answer::resolve_exec_tool_worktree_for_user(
                    &*service.fs,
                    &service.config,
                    &service.user_resolver,
                    &*service.user_dirs,
                    &service.tddy_data_dir,
                    &request,
                ) {
                    Ok((os_user, sessions_base, worktree_root)) => agent_roster::dispatch_envelope(
                        service
                            .host
                            .run_exec_tool_locally(
                                &request,
                                &sessions_base,
                                &worktree_root,
                                &os_user,
                            )
                            .await,
                    ),
                    Err(status) => {
                        serde_json::json!({ "is_error": true, "error": status.message() })
                            .to_string()
                    }
                };
                // Back to RUNNING, not IDLE: the tool returned, but the turn that called it has
                // not, and an idle badge on a turn still in flight is the one that misleads.
                service.note_agent_activity(
                    &session_id,
                    &session_dir,
                    &agent_id,
                    crate::session_agent_status::ManagedAgentState::Prompting,
                    format!("{} finished", request.tool_name),
                );
                answer
            })
        })
    }

    /// Record what a roster agent is doing, and push the roster that says so.
    ///
    /// One rule, in `tddy-session-agents`: the nine family-B handlers set the same badges, and two
    /// copies would let a status set on this path — the local agent's own tool dispatch, the only
    /// place this daemon sees a loop *enter* a tool call — disagree with one set on theirs.
    pub(crate) fn note_agent_activity(
        &self,
        session_id: &str,
        session_dir: &Path,
        agent_id: &str,
        state: crate::session_agent_status::ManagedAgentState,
        summary: impl AsRef<str>,
    ) {
        crate::note_agent_activity(
            &self.session_agent_rosters,
            self.hosted_clone_for(session_id).is_some(),
            session_id,
            session_dir,
            agent_id,
            state,
            summary,
        );
    }
}

use crate::hosted_clone_start;

use crate::departed_daemon;

use crate::conversation_open_forward;

use crate::clone_readiness;

#[cfg(test)]
#[path = "svc_start_hosted_agent_clone/model_loops_refusal_tests.rs"]
mod model_loops_refusal_tests;
