use async_trait::async_trait;
use prost::Message as _;

use super::SESSION_AGENT_SERVICE;

use tddy_service_interface::proto::session_agents_svc::AgentConversationChunk;

use tddy_service_interface::proto::session_agents_svc::PromptAgentConversationRequest;

use tddy_service_interface::proto::session_agents_svc::OpenAgentConversationRequest;

use tddy_session_agents::ports::AgentConversationPeers;

use tddy_discovery_api::api::subagent::{AnsweredBy, SubagentSession};

use tddy_session_agents::ports::AgentSessions;

use tddy_session_agents::ports::RosterBroadcast;

use crate::connection_service::{agent_roster, seed_codebase};
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;

use tddy_session_agents::ports::AdmittedAgent;

use std::path::Path;

use tddy_session_agents::ports::AgentAdmission;

use tddy_rpc::Status;

use tddy_core::SessionAgentRecord;

use tddy_session_agents::ports::AgentCatalog;

use super::super::agent_host_callbacks::AgentRoster;

/// The defs this daemon can resolve an agent id against — its own `<tddyhome>/agents` entries and
/// its model registry's assistants, or a peer's own `ListSubagents` for an id naming that peer.
pub(crate) struct DefsResolvableFromThisDaemon {
    pub(crate) roster: AgentRoster,
}

#[async_trait]
impl AgentCatalog for DefsResolvableFromThisDaemon {
    async fn record_for(&self, agent_id: &str) -> Result<SessionAgentRecord, Status> {
        self.roster.roster_record_for_agent_id(agent_id).await
    }
}

/// What this daemon settles before a roster entry is written: whether the session can actually
/// enforce the withdrawal the agent declares, and — for an agent a peer owns — the checkout on that
/// peer the entry will name.
pub(crate) struct ClonesClaimedOnOwningPeers {
    pub(crate) roster: AgentRoster,
    pub(crate) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

#[async_trait]
impl AgentAdmission for ClonesClaimedOnOwningPeers {
    async fn admit(
        &self,
        session_id: &str,
        session_dir: &Path,
        record: &SessionAgentRecord,
        session_token: &str,
    ) -> Result<AdmittedAgent, Status> {
        let metadata = seed_codebase::read_session_metadata(&*self.fs, session_id, session_dir)?;
        let codebase = seed_codebase::SeedCodebase::of_session_metadata(session_dir, &metadata);
        agent_roster::refuse_unenforceable_withdrawal(session_id, &codebase, record)?;
        tddy_session_agents::coding_agent::refuse_unconfinable_harness(
            session_id,
            record,
            metadata.managed_codebase,
            &*self.roster.coding_agents,
        )?;
        if record.daemon_instance_id == local_instance_id_for_config(&self.roster.config) {
            // A local agent works the session's real worktree: there is no clone to claim, and no
            // room to open that the session does not already have.
            return Ok(AdmittedAgent {
                daemon_instance_id: record.daemon_instance_id.clone(),
                codebase_session_id: None,
                commissioned: false,
            });
        }
        let clone = self
            .roster
            .claim_agent_clone(
                session_id,
                &codebase,
                &record.daemon_instance_id,
                session_token,
            )
            .await?;
        Ok(AdmittedAgent {
            daemon_instance_id: record.daemon_instance_id.clone(),
            codebase_session_id: Some(clone.codebase_session_id),
            commissioned: clone.commissioned,
        })
    }

    async fn withdraw(&self, session_id: &str, admitted: &AdmittedAgent, session_token: &str) {
        let Some(codebase_session_id) = admitted.codebase_session_id.clone() else {
            return;
        };
        self.roster
            .unwind_agent_clone_claim(
                session_id,
                &admitted.daemon_instance_id,
                &seed_codebase::ClaimedAgentClone {
                    codebase_session_id,
                    commissioned: admitted.commissioned,
                },
                session_token,
            )
            .await;
    }

    async fn tear_down(
        &self,
        session_id: &str,
        daemon_instance_id: &str,
        codebase_session_id: &str,
        session_token: &str,
    ) -> Result<(), Status> {
        self.roster
            .tear_down_agent_clone(
                session_id,
                daemon_instance_id,
                codebase_session_id,
                session_token,
            )
            .await
    }
}

/// The session room a roster snapshot is broadcast into, when this daemon hosts one.
pub(crate) struct TheSessionsOwnRoom {
    pub(crate) roster: AgentRoster,
}

#[async_trait]
impl RosterBroadcast for TheSessionsOwnRoom {
    async fn broadcast(
        &self,
        session_id: &str,
        roster: &tddy_service_interface::proto::session_agents_svc::SessionAgentRoster,
    ) {
        self.roster.broadcast_roster(session_id, roster).await;
    }
}

/// The turn loops this daemon can open — one against a clone it holds for a peer's session, one
/// against a session's own worktree — and the two refusals that decide whether it should.
pub(crate) struct TurnLoopsThisDaemonCanOpen {
    pub(crate) roster: AgentRoster,
    /// The tokens this daemon signs and verifies with — what reads the agent principal off a token.
    /// `None` on a host built without them, which mints no agent token, so no caller is the agent.
    pub(crate) session_tokens: Option<tddy_daemon_auth_session_tokens::SessionTokens>,
}

#[async_trait]
impl AgentSessions for TurnLoopsThisDaemonCanOpen {
    fn hosts_a_clone_for(&self, session_id: &str) -> bool {
        self.roster.hosted_clone_for(session_id).is_some()
    }

    async fn open_owned(
        &self,
        session_id: &str,
        agent_id: &str,
        system_prompt: Option<&str>,
    ) -> Result<Option<Box<dyn SubagentSession>>, Status> {
        let Some(clone) = self.roster.hosted_clone_for(session_id) else {
            return Ok(None);
        };
        self.roster
            .open_owned_agent_session(agent_id, &clone, system_prompt)
            .await
            .map(Some)
    }

    async fn open_local(
        &self,
        session_id: &str,
        conversation_id: &str,
        session_dir: &Path,
        record: &SessionAgentRecord,
        session_token: &str,
        system_prompt: Option<&str>,
    ) -> Result<Box<dyn SubagentSession>, Status> {
        self.roster
            .open_local_agent_session(
                session_id,
                conversation_id,
                session_dir,
                record,
                session_token,
                system_prompt,
            )
            .await
    }

    fn refuse_unready_clone(
        &self,
        session_id: &str,
        record: &SessionAgentRecord,
    ) -> Result<(), Status> {
        self.roster.refuse_unready_clone(session_id, record)
    }

    async fn refuse_departed_owner(&self, daemon_instance_id: &str) -> Result<(), Status> {
        self.roster.refuse_departed_daemon(daemon_instance_id).await
    }

    fn conversation_closed(&self, conversation_id: &str) {
        self.roster.conversation_closed(conversation_id);
    }

    /// The login a user's answer is recorded under — refused for the agent's own token, which
    /// answers through `subagent_resume` and never as the user.
    fn github_user(&self, session_token: &str) -> Result<String, Status> {
        let login = self.roster.session_github_user(session_token)?;
        if self.carries_the_agent_principal(session_token) {
            return Err(Status::permission_denied(
                "this token is the session agent's: the main agent answers a permission request \
                 through subagent_resume, not as the user",
            ));
        }
        Ok(login)
    }

    /// The main agent when this daemon's keys verify `session_token` and it carries the agent
    /// principal; otherwise the user the token authenticates. Authentication stays the user
    /// resolver's, as on every other call: the principal only says whose the authenticated call is.
    fn answerer(&self, session_token: &str) -> Result<AnsweredBy, Status> {
        let login = self.roster.session_github_user(session_token)?;
        Ok(if self.carries_the_agent_principal(session_token) {
            AnsweredBy::MainAgent
        } else {
            AnsweredBy::User(login)
        })
    }
}

impl TurnLoopsThisDaemonCanOpen {
    /// Whether this daemon's keys verify `session_token` and it was minted for the session's agent.
    /// A token they cannot verify is never the agent's.
    fn carries_the_agent_principal(&self, session_token: &str) -> bool {
        self.session_tokens.as_ref().is_some_and(|tokens| {
            tokens
                .verifier()
                .verify_now(session_token)
                .is_ok_and(|claims| {
                    claims.principal == Some(tddy_github_session_token::TokenPrincipal::Agent)
                })
        })
    }
}

/// How a conversation with an agent another daemon owns reaches that daemon: over this daemon's
/// common room, re-addressed to the *owner* rather than to whoever holds the roster.
///
/// Re-addressing is the point. A request still naming the daemon holding the roster would be routed
/// back here on that axis, and the two daemons would hand the same turn to each other.
pub(crate) struct ConversationsForwardedOverTheCommonRoom {
    pub(crate) roster: AgentRoster,
}

#[async_trait]
impl AgentConversationPeers for ConversationsForwardedOverTheCommonRoom {
    async fn open(
        &self,
        request: &OpenAgentConversationRequest,
        owner: &str,
        conversation_id: &str,
    ) -> Result<(), Status> {
        self.roster
            .forward_open_agent_conversation(
                &tddy_service_interface::proto::session_agents_svc::OpenAgentConversationRequest {
                    session_token: request.session_token.clone(),
                    session_id: request.session_id.clone(),
                    daemon_instance_id: owner.to_string(),
                    agent_id: request.agent_id.clone(),
                    conversation_id: conversation_id.to_string(),
                    // The caller's, and the owner is the only side that can apply it: it runs the
                    // turn loop. Dropped here, the conversation would open under the def's prompt
                    // with nothing on either side saying the override was discarded.
                    system_prompt: request.system_prompt.clone(),
                },
                owner,
                conversation_id,
            )
            .await
    }

    async fn prompt(
        &self,
        request: &PromptAgentConversationRequest,
        owner: &str,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<AgentConversationChunk, Status>>, Status>
    {
        let slot = self
            .roster
            .peer_routing
            .common_room_slot("PromptAgentConversation")?;
        // Re-addressed and otherwise forwarded whole: a field this daemon dropped on the way
        // through — the caller's turn budget, say — would have the owner run a turn nobody asked
        // for, with nothing on either side saying the request was reshaped.
        let forwarded =
            tddy_service_interface::proto::session_agents_svc::PromptAgentConversationRequest {
                daemon_instance_id: owner.to_string(),
                ..request.clone()
            };
        let peer = slot
            .forward_server_stream_to_peer(
                owner,
                SESSION_AGENT_SERVICE,
                "PromptAgentConversation",
                forwarded.encode_to_vec(),
                |bytes| {
                    tddy_service_interface::proto::session_agents_svc::AgentConversationChunk::decode(
                        bytes.as_slice(),
                    )
                    .map_err(|e| {
                        Status::internal(format!("decode AgentConversationChunk from peer: {e}"))
                    })
                },
            )
            .await?;
        Ok(peer)
    }

    async fn resume(
        &self,
        request: &tddy_service_interface::proto::session_agents_svc::ResumeAgentConversationRequest,
        owner: &str,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<AgentConversationChunk, Status>>, Status>
    {
        let slot = self
            .roster
            .peer_routing
            .common_room_slot("ResumeAgentConversation")?;
        let forwarded =
            tddy_service_interface::proto::session_agents_svc::ResumeAgentConversationRequest {
                daemon_instance_id: owner.to_string(),
                ..request.clone()
            };
        slot.forward_server_stream_to_peer(
            owner,
            SESSION_AGENT_SERVICE,
            "ResumeAgentConversation",
            forwarded.encode_to_vec(),
            |bytes| {
                tddy_service_interface::proto::session_agents_svc::AgentConversationChunk::decode(
                    bytes.as_slice(),
                )
                .map_err(|e| {
                    Status::internal(format!("decode AgentConversationChunk from peer: {e}"))
                })
            },
        )
        .await
    }

    async fn cancel(
        &self,
        session_token: &str,
        session_id: &str,
        owner: &str,
        conversation_id: &str,
        keep_conversation: bool,
    ) -> Result<bool, Status> {
        self.roster
            .forward_cancel_agent_conversation(
                session_token,
                session_id,
                owner,
                conversation_id,
                keep_conversation,
            )
            .await
    }

    async fn answer_permission(
        &self,
        session_token: &str,
        session_id: &str,
        owner: &str,
        request: &tddy_service_interface::proto::session_agents_svc::AnswerAgentPermissionRequest,
    ) -> Result<
        tddy_service_interface::proto::session_agents_svc::AnswerAgentPermissionResponse,
        Status,
    > {
        self.roster
            .forward_answer_agent_permission(session_token, session_id, owner, request)
            .await
    }
}
