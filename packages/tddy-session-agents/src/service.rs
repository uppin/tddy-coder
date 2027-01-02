//! The `session_agents.SessionAgentService` implementation, and the entry the daemon's wiring
//! layer registers.
//!
//! All ten methods answer about a session's **live** roster: which agents are attached to it right
//! now, what each is doing, and what has been asked of them. Every one starts by resolving the
//! session directory from the caller's own token — a caller holding a valid token must not be able
//! to name a roster it does not own — which is why [`crate::ports::SessionDirResolver`] is a
//! resolver rather than a base path.
//!
//! # What is deliberately not here
//!
//! `daemon_instance_id` routing is **not** implemented in this crate, for the reason node 6's
//! `tddy-session-files` gives: forwarding a call to the peer that holds the roster needs the
//! common-room slot, the eligible-daemon roster and the LiveKit forwarding clients, all of which
//! are the daemon's transport layer. The daemon wraps this implementation in its own routing layer
//! (`tddy-daemon`'s `PeerRoutedSessionAgents`), which is where that fork lives.
//!
//! The forward that follows the **agent's** owning daemon is a different decision and *is* made
//! here: it can only be taken after the roster entry naming the owner has been read, which is this
//! crate's read. Delivering it is [`crate::ports::AgentConversationPeers`]'.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::HOST_DOCUMENT_FRAME_BYTES;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session_agents_svc::{
    AgentConversationChunk, AnswerAgentPermissionRequest, AnswerAgentPermissionResponse,
    AttachSessionAgentRequest, CancelAgentConversationRequest, CancelAgentConversationResponse,
    DetachSessionAgentRequest, ListSessionAgentsRequest, OpenAgentConversationRequest,
    OpenAgentConversationResponse, PromptAgentConversationRequest, ReportAgentCloneStateRequest,
    ReportAgentCloneStateResponse, ReportAgentConversationStateRequest,
    ReportAgentConversationStateResponse, ResumeAgentConversationRequest, SessionAgentRoster,
    StreamSessionAgentsRequest,
};
use tddy_worktree_service_api::api::stream::MpscResultStream;

use tddy_discovery_api::api::subagent::{
    AnsweredBy, MessageDescriptor, MessageId, MessageRole, PermissionAnswer, PermissionAnswering,
    PromptOutcome, SubagentSession, TurnCancelling, TurnRequest,
};
use tddy_service_interface::proto::session_agents_svc::AgentMessageDescriptor;

use crate::agent_conversations::{AgentConversation, AnswerRoute, PromptRouting, TurnCancelRoute};
use crate::conversation_recorder::{take_recorded_turn, ConversationRecorder, SessionClaim};
use crate::conversation_status::{self, ConversationStatus};
use crate::conversation_transcript::{answered_frame, now_unix_ms};
use crate::ports::{AgentSessions, SessionAgentPorts};
use crate::session_agent_status::ManagedAgentState;

/// The `session_agents.SessionAgentService` implementation.
pub struct SessionAgentServiceImpl {
    ports: SessionAgentPorts,
}

impl SessionAgentServiceImpl {
    #[must_use]
    pub fn new(ports: SessionAgentPorts) -> Self {
        Self { ports }
    }

    /// The session directory a request addresses, authenticated and validated by the host.
    fn session_dir(
        &self,
        session_token: &str,
        session_id: &str,
    ) -> Result<std::path::PathBuf, Status> {
        (self.ports.session_dirs)(session_token, session_id)
    }

    /// A conversation whose turns run on this host. Its recorder is opened here, before the conversation is
    /// reachable, so the updates of its first turn are not missed.
    fn local_conversation(
        &self,
        session_id: &str,
        agent_id: &str,
        session_dir: &std::path::Path,
        conversation_id: &str,
        session: Box<dyn SubagentSession>,
    ) -> Result<AgentConversation, Status> {
        let recorder = ConversationRecorder::open(
            self.ports.fs.clone(),
            session_dir,
            session_id,
            conversation_id,
            Arc::clone(&self.ports.conversation_frames),
            Arc::clone(&self.ports.activity),
            session.as_ref(),
        )
        .map_err(|e| {
            Status::internal(format!(
                "conversation '{conversation_id}' could not open its transcript: {e}"
            ))
        })?;
        // Read before the session is boxed behind its lock: a turn waiting on a permission request holds
        // that lock, and the answer to the request still has to reach it.
        let answering = session.permission_answerer();
        let cancelling = session.turn_canceller();
        Ok(AgentConversation::Local {
            session_id: session_id.to_string(),
            agent_id: agent_id.to_string(),
            session: Arc::new(tokio::sync::Mutex::new(session)),
            closed: Arc::new(tokio::sync::Notify::new()),
            recorder: Arc::new(recorder),
            answering,
            cancelling,
        })
    }

    /// Record what a roster agent is doing, and push the roster that says so — see
    /// [`crate::status_reporting::note_agent_activity`], which the daemon's own local-agent tool
    /// dispatch calls too.
    fn note_agent_activity(
        &self,
        session_id: &str,
        session_dir: &std::path::Path,
        agent_id: &str,
        state: ManagedAgentState,
        summary: impl AsRef<str>,
    ) {
        crate::status_reporting::note_agent_activity(
            &self.ports.rosters,
            self.ports.sessions.hosts_a_clone_for(session_id),
            session_id,
            session_dir,
            agent_id,
            state,
            summary,
        );
    }

    /// A callback that puts one agent back to IDLE, for the two places a turn can end.
    ///
    /// A callback rather than a second [`Self::note_agent_activity`] call at each site, because
    /// both sites end a turn from inside a spawned task that outlives the handler: whatever reports
    /// the end has to own everything it names.
    fn turn_end_reporter(
        &self,
        session_id: &str,
        session_dir: &std::path::Path,
        agent_id: &str,
    ) -> impl Fn(String) + Send + 'static {
        let rosters = Arc::clone(&self.ports.rosters);
        let sessions = Arc::clone(&self.ports.sessions);
        let session_id = session_id.to_string();
        let session_dir = session_dir.to_path_buf();
        let agent_id = agent_id.to_string();
        move |summary| {
            if sessions.hosts_a_clone_for(&session_id) {
                return;
            }
            // Guarded rather than written outright: by the time a turn is observed to have ended, a
            // cancel or a detach may already have moved this agent on, and an unconditional write
            // would resurrect a conversation that is gone.
            if rosters
                .activity()
                .record_turn_end(&session_id, &agent_id, summary)
            {
                crate::status_reporting::republish_quietly(
                    &rosters,
                    &session_id,
                    &session_dir,
                    &agent_id,
                );
            }
        }
    }

    /// Pass a peer's answer through unchanged, noting when it ends.
    ///
    /// The turn loop of a remote agent runs on its owning daemon, but the roster that reports its
    /// status is held *here* — so without this relay a forwarded turn would raise the badge to
    /// RUNNING and never lower it. Frames and errors are forwarded verbatim and in order: the
    /// caller must not be able to tell a relayed stream from a direct one, which is the same
    /// property [`AgentConversation`]'s two variants exist to hold.
    fn relay_watching_for_the_turn_to_end(
        &self,
        mut peer: tokio::sync::mpsc::UnboundedReceiver<Result<AgentConversationChunk, Status>>,
        session_id: &str,
        session_dir: &std::path::Path,
        agent_id: &str,
    ) -> tokio::sync::mpsc::UnboundedReceiver<Result<AgentConversationChunk, Status>> {
        let turn_ended = self.turn_end_reporter(session_id, session_dir, agent_id);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(frame) = peer.recv().await {
                if tx.send(frame).is_err() {
                    // The caller hung up. The turn is no longer being read, so it is over as far as
                    // anything here can tell — and leaving the badge up would strand it.
                    break;
                }
            }
            turn_ended("answered".to_string());
        });
        rx
    }

    /// Run one turn of an open conversation — prompted or resumed — and stream its answer.
    ///
    /// The whole of both handlers. What differs between them is [`TurnOnAConversation`]: the
    /// turn it asks for, the line the roster row shows, and which forward the owning daemon is
    /// reached by. Everything else — resolving the session, refusing a departed owner, stamping
    /// the badge, serialising on the conversation's own lock, and framing the answer — is one
    /// implementation, because two copies of it are two chances for a resume to behave unlike a
    /// prompt in a way nobody asked for.
    async fn take_a_turn(
        &self,
        turn: TurnOnAConversation,
    ) -> Result<Response<MpscResultStream<AgentConversationChunk>>, Status> {
        let session_dir = self.session_dir(turn.session_token(), turn.session_id())?;

        // Everything the turn needs is taken out of the map under one lock, and the guard is
        // dropped before anything is awaited on it. The agent id comes out with it: the request
        // names a conversation, not an agent, and the status is recorded per agent.
        let (routing, agent_id) = self
            .ports
            .conversations
            .routing_for(turn.conversation_id())
            .await
            .ok_or_else(|| {
                Status::not_found(format!(
                    "conversation '{}' is not open on session '{}'",
                    turn.conversation_id(),
                    turn.session_id()
                ))
            })?;

        // Built before the badge is stamped, so a request the conversation cannot run — a yield
        // conditions array that never parses — is refused while the conversation still shows what
        // it was doing, not a Prompting badge over a turn that never started.
        let requested = turn.turn_request().map_err(Status::invalid_argument)?;
        // What the conversation's transcript records as the prompt; `None` for a resume.
        let prompt = requested.prompt_text().map(str::to_string);

        // A permission answer is claimed before the badge is stamped: when it is refused as delivered it
        // starts no turn, so the conversation's badge keeps showing the turn it is still running.
        let claimed = match (&routing, requested.permission_answer()) {
            (
                PromptRouting::Local {
                    session,
                    answering: Some(answering),
                    ..
                },
                Some(answer),
            ) => Some(claim_for_answer(session, &**answering, answer, || {
                conversation_status::record(
                    &*self.ports.fs,
                    &*self.ports.activity,
                    &session_dir,
                    turn.session_id(),
                    turn.conversation_id(),
                    ConversationStatus::Running,
                )
            })?),
            _ => None,
        };

        // Stamped before either branch runs, so the badge changes when the turn starts rather than
        // when it is first observed to have started.
        self.note_agent_activity(
            turn.session_id(),
            &session_dir,
            &agent_id,
            ManagedAgentState::Prompting,
            turn.activity_summary(),
        );

        let (claim, closed, recorder) = match routing {
            PromptRouting::Local {
                session,
                closed,
                recorder,
                ..
            } => {
                let claim = match claimed {
                    Some(guard) => SessionClaim::Claimed(guard),
                    None => SessionClaim::Wait(session),
                };
                (claim, closed, recorder)
            }
            PromptRouting::Remote(daemon_instance_id) => {
                self.ports
                    .sessions
                    .refuse_departed_owner(&daemon_instance_id)
                    .await?;
                let rx = match &turn {
                    TurnOnAConversation::Prompt(req) => {
                        self.ports.peers.prompt(req, &daemon_instance_id).await?
                    }
                    TurnOnAConversation::Resume(req) => {
                        self.ports.peers.resume(req, &daemon_instance_id).await?
                    }
                };
                // Relayed rather than handed straight back, for one reason: the roster this host
                // holds is what reports the status, and the end of the peer's stream is the only
                // moment this side learns the turn is over. Passed through unchanged — the caller
                // sees the peer's frames in the peer's order, errors included.
                return Ok(Response::new(MpscResultStream::from(
                    self.relay_watching_for_the_turn_to_end(
                        rx,
                        turn.session_id(),
                        &session_dir,
                        &agent_id,
                    ),
                )));
            }
        };

        // The turn loop runs here. Spawned rather than awaited so the stream's frames are produced
        // while the caller reads them, and awaited on the *conversation's* lock alone: two turns on
        // one conversation are still serialized, but the map of open conversations is not held, so a
        // cancel can land while this turn is in flight — which is the only moment a cancel matters.
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let conversation_id = turn.conversation_id().to_string();
        let turn_ended = self.turn_end_reporter(turn.session_id(), &session_dir, &agent_id);
        tokio::spawn(async move {
            // Recorded before the answer goes out, so a transcript read after the answer arrives already holds
            // the turn. A turn that cannot be written fails rather than answering: the caller would take an answer
            // the conversation's record does not hold, and a replay would show a conversation that never had this turn.
            match take_recorded_turn(claim, &recorder, &closed, requested, prompt.as_deref()).await
            {
                Ok(outcome) => {
                    // Framed rather than sent whole: over LiveKit anything past MAX_CHUNK_FRAME_BYTES is
                    // chunk-framed, and one lost chunk frame wedges the call with no error at all.
                    let frames = agent_turn_frames(&outcome);
                    // Reported after the frames are on the wire, not before: a badge that drops to
                    // idle while the answer is still arriving is one a reader acts on too early.
                    let answered = format!(
                        "answered ({} chars)",
                        outcome
                            .content
                            .iter()
                            .map(|block| block.text.chars().count())
                            .sum::<usize>()
                    );
                    for frame in frames {
                        if tx.send(Ok(frame)).is_err() {
                            // The caller hung up mid-answer. The turn is over either way, and a
                            // badge left up would strand it.
                            turn_ended(answered);
                            return;
                        }
                    }
                    turn_ended(answered);
                }
                Err(error) => {
                    let (badge, status) = error.into_reply(&conversation_id);
                    if let Some(badge) = badge {
                        turn_ended(badge);
                    }
                    let _ = tx.send(Err(status));
                }
            }
        });
        Ok(Response::new(MpscResultStream::from(rx)))
    }
}

/// One request to take a turn on an open conversation, in whichever of the two shapes the wire
/// carried it.
///
/// Held as the decoded request rather than reduced to a [`TurnRequest`] straight away, because a
/// turn addressed to an agent another daemon owns is **forwarded**, and what is forwarded is the
/// request as it arrived.
enum TurnOnAConversation {
    Prompt(PromptAgentConversationRequest),
    Resume(ResumeAgentConversationRequest),
}

impl TurnOnAConversation {
    fn session_token(&self) -> &str {
        match self {
            Self::Prompt(req) => &req.session_token,
            Self::Resume(req) => &req.session_token,
        }
    }

    fn session_id(&self) -> &str {
        match self {
            Self::Prompt(req) => &req.session_id,
            Self::Resume(req) => &req.session_id,
        }
    }

    fn conversation_id(&self) -> &str {
        match self {
            Self::Prompt(req) => &req.conversation_id,
            Self::Resume(req) => &req.conversation_id,
        }
    }

    /// One line for the agent's roster row, saying what the turn was asked to do.
    ///
    /// A resume says what it changed rather than repeating a prompt it does not have: an operator
    /// watching the row needs to see that the conversation went back, and "prompted:" followed by
    /// nothing would read as an agent asked an empty question.
    fn activity_summary(&self) -> String {
        match self {
            Self::Prompt(req) => format!("prompted: {}", req.prompt),
            Self::Resume(req) => match (&req.from_message_id, &req.correction) {
                (Some(id), Some(correction)) => {
                    format!("resumed from message '{id}', corrected: {correction}")
                }
                (Some(id), None) => format!("resumed from message '{id}'"),
                (None, Some(correction)) => format!("resumed, corrected: {correction}"),
                (None, None) => "resumed".to_string(),
            },
        }
    }

    /// What this request asks the conversation to do, in the conversation's own vocabulary.
    ///
    /// Fallible on the request's own shape: the yield conditions it sent must run as written, and
    /// a replacement the resume carries that is not a replacement this build can parse is refused
    /// **here**, before any turn runs, rather than dropped — the caller asked for its call and
    /// result to be part of the history, and a resume that continues without them does less than
    /// was asked.
    fn turn_request(&self) -> Result<TurnRequest, String> {
        match self {
            Self::Prompt(req) => Ok(within(
                with_yield_conditions(
                    TurnRequest::prompting(&req.prompt),
                    &req.yield_conditions_json,
                )?,
                req.max_turns,
            )),
            Self::Resume(req) => {
                let mut requested = TurnRequest::resuming();
                if let Some(id) = &req.from_message_id {
                    requested = requested.from_message(MessageId::from(id.clone()));
                }
                if let Some(correction) = &req.correction {
                    requested = requested.with_correction(correction.clone());
                }
                let requested = crate::permission_wire::with_permission_answer(
                    with_replacement(
                        with_yield_conditions(requested, &req.yield_conditions_json)?,
                        &req.replacement_json,
                    )?,
                    &req.permission_answer_json,
                )?;
                let requested = crate::permission_wire::with_permission_deferral(
                    requested,
                    req.defer_permission_to_user.as_deref(),
                    &req.permission_answer_json,
                )?;
                Ok(within(requested, req.max_turns))
            }
        }
    }
}

/// Apply the caller's replacement where the resume sent one, appending after any rewind and
/// correction. An unparseable object is an error naming the request, not a silent resume without
/// it: the caller asked for its call and result to be part of the history, and continuing without
/// them does less than was asked.
fn with_replacement(requested: TurnRequest, replacement_json: &str) -> Result<TurnRequest, String> {
    if replacement_json.is_empty() {
        return Ok(requested);
    }
    let replacement =
        serde_json::from_str::<tddy_discovery_api::api::subagent::Replacement>(replacement_json)
            .map_err(|e| {
                format!("ResumeAgentConversation replacement_json is not a replacement: {e}")
            })?;
    if replacement.tool.is_empty() {
        return Ok(requested);
    }
    tddy_discovery_api::api::subagent::validate_replacement(&replacement)?;
    Ok(requested.with_replacement(replacement))
}

/// Apply the caller's yield conditions where the request sent any, leaving the turn unconditional
/// where it did not. An unparseable array is an error naming the request, not a silent no-conditions
/// turn: the caller asked to be handed control at a point, and running past it does the opposite.
/// A well-formed list — empty included — runs on to the turn, where its own validation rules.
fn with_yield_conditions(
    requested: TurnRequest,
    yield_conditions_json: &str,
) -> Result<TurnRequest, String> {
    if yield_conditions_json.is_empty() {
        return Ok(requested);
    }
    let conditions =
        serde_json::from_str::<Vec<tddy_discovery_api::api::subagent::YieldCondition>>(
            yield_conditions_json,
        )
        .map_err(|e| format!("yieldConditions is not a list of conditions: {e}"))?;
    Ok(requested.with_yield_conditions(conditions))
}

/// Apply a caller's turn budget where it sent one, leaving the agent definition's own alone where
/// it did not.
fn within(requested: TurnRequest, max_turns: Option<u32>) -> TurnRequest {
    match max_turns {
        Some(max_turns) => requested.within_turns(max_turns),
        None => requested,
    }
}

/// The stop reason a turn ended with, as the wire names it.
#[must_use]
pub fn agent_stop_reason(reason: tddy_discovery_api::api::subagent::StopReason) -> &'static str {
    match reason {
        tddy_discovery_api::api::subagent::StopReason::EndTurn => "EndTurn",
        tddy_discovery_api::api::subagent::StopReason::MaxTurnRequests => "MaxTurnRequests",
        tddy_discovery_api::api::subagent::StopReason::Cancelled => "Cancelled",
        tddy_discovery_api::api::subagent::StopReason::ContextExhausted => "ContextExhausted",
        tddy_discovery_api::api::subagent::StopReason::MaxTokens => "MaxTokens",
        tddy_discovery_api::api::subagent::StopReason::YieldedToCaller => "YieldedToCaller",
        tddy_discovery_api::api::subagent::StopReason::PermissionRequested => "PermissionRequested",
    }
}

/// Split one agent turn's answer into ordered [`HOST_DOCUMENT_FRAME_BYTES`] frames.
///
/// The stop reason rides the **final** frame, and an empty answer still yields exactly one frame, so
/// a consumer never has to tell "said nothing" from "nothing arrived" and a stream that ends without
/// a `last` frame is unambiguously a truncation. Framed rather than sent whole for the reason
/// `StreamExecuteTool` frames its results: over LiveKit anything past `MAX_CHUNK_FRAME_BYTES` is
/// chunk-framed, and one lost chunk frame wedges the call with no error at all
/// (`docs/ft/coder/rpc-multi-transport.md`).
#[must_use]
pub fn agent_conversation_frames(content: &str, stop_reason: &str) -> Vec<AgentConversationChunk> {
    let mut frames: Vec<AgentConversationChunk> = Vec::new();
    let mut rest = content;
    while !rest.is_empty() {
        // Split on a char boundary at or below the budget: a frame cut mid-codepoint would not be a
        // `String` at all, and the two halves would each decode as replacement characters.
        let mut take = rest.len().min(HOST_DOCUMENT_FRAME_BYTES);
        while take > 0 && !rest.is_char_boundary(take) {
            take -= 1;
        }
        let (head, tail) = rest.split_at(take);
        frames.push(AgentConversationChunk {
            content_chunk: head.to_string(),
            ..Default::default()
        });
        rest = tail;
    }
    if frames.is_empty() {
        frames.push(AgentConversationChunk::default());
    }
    let last = frames.last_mut().expect("at least one frame");
    last.stop_reason = stop_reason.to_string();
    last.last = true;
    frames
}

/// One turn's whole answer as the frames a caller reads it from.
///
/// Everything a turn knows only once it has ended rides the **final** frame, beside the stop
/// reason and for the same reason: the transcript a turn appended and the budget it actually ran
/// under are not facts about the answer's text, and a consumer that read them off an early frame
/// would be reading them before they existed.
#[must_use]
pub fn agent_turn_frames(outcome: &PromptOutcome) -> Vec<AgentConversationChunk> {
    let content = outcome
        .content
        .iter()
        .map(|block| block.text.as_str())
        .collect::<Vec<_>>()
        .join("");
    let mut frames = agent_conversation_frames(&content, agent_stop_reason(outcome.stop_reason));
    let last = frames.last_mut().expect("at least one frame");
    last.messages = outcome.messages.iter().map(message_descriptor).collect();
    last.clamped_max_turns = outcome.clamped_max_turns;
    // The yield report rides the final frame beside the stop reason that says it happened, the
    // same shape the MCP outcome carries — serialized cannot fail on a condition this build
    // itself parsed.
    last.fired_condition_json = outcome
        .fired_condition
        .as_ref()
        .and_then(|fired| serde_json::to_string(fired).ok())
        .unwrap_or_default();
    last.yielded_message_id = outcome
        .yielded_message_id
        .as_ref()
        .map(|id| id.to_string())
        .unwrap_or_default();
    // The permission request a paused coding-agent turn names rides the final frame too: the turn
    // paused on it, and the caller answers it with a resume.
    last.permission_request_json =
        crate::permission_wire::permission_request_json(outcome.permission_request.as_ref());
    frames
}

/// One history message as the wire describes it.
///
/// The role is spelled out rather than sent as an enum ordinal: a reader that does not know a
/// spelling refuses it naming the spelling (`RemoteAgentSession`), which is the same contract the
/// stop reason is carried under and for the same reason — a message described as the wrong speaker
/// is worse than one the reader admits it cannot describe.
fn message_descriptor(described: &MessageDescriptor) -> AgentMessageDescriptor {
    AgentMessageDescriptor {
        id: described.id.to_string(),
        role: agent_message_role(described.role).to_string(),
        tool: described.tool.clone().unwrap_or_default(),
        // Names only: `tool_calls` is a `repeated string` here. See the TODO on
        // `tddy_tools::session_agents::conversation::parse_message_descriptor`, which reads it back.
        tool_calls: described
            .tool_calls
            .iter()
            .map(|call| call.name.clone())
            .collect(),
        is_error: described.is_error,
        preview: described.preview.clone(),
        // The summary rides as an externally tagged JSON object, string-typed like `stop_reason`
        // — the same shape the MCP turn outcome carries, so a caller reads one shape everywhere.
        result_summary_json: described
            .result_summary
            .as_ref()
            .and_then(|summary| serde_json::to_string(summary).ok())
            .unwrap_or_default(),
    }
}

/// The wire spelling of a history message's role.
#[must_use]
pub fn agent_message_role(role: MessageRole) -> &'static str {
    match role {
        MessageRole::System => "system",
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
        MessageRole::Tool => "tool",
    }
}

#[async_trait]
impl tddy_service_interface::proto::session_agents_svc::SessionAgentService
    for SessionAgentServiceImpl
{
    /// Attach one agent to a session's live roster.
    ///
    /// Idempotent on `(session, agent_id)`: re-attaching an already attached agent returns the
    /// roster unchanged and does not bump `rev`.
    async fn attach_session_agent(
        &self,
        request: Request<AttachSessionAgentRequest>,
    ) -> Result<Response<SessionAgentRoster>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        let mut record = self.ports.catalog.record_for(&req.agent_id).await?;
        record.placement = crate::agent_placement::placement_from_wire(req.placement)?;
        // An agent the session already holds keeps the placement it was attached with. The other one
        // is refused here, before admission, so no checkout is claimed for an entry the roster would
        // not take; the same placement falls through to the idempotent attach below.
        let attached = self
            .ports
            .rosters
            .entry(&req.session_id, &session_dir, &record.agent_id)?;
        crate::agent_placement::refuse_placement_change(
            &req.session_id,
            attached.as_ref(),
            record.placement,
        )?;

        // An agent owned by a peer reads a checkout on that peer, so the entry has to name one
        // before it is written. Claiming it is also what opens the session's room — and both happen
        // before the roster is touched, so an attach that cannot be completed leaves the session
        // looking exactly as it did (PRD § What attach does: "no roster entry, no half-built clone,
        // no room membership").
        let admitted = self
            .ports
            .admission
            .admit(&req.session_id, &session_dir, &record, &req.session_token)
            .await?;
        // Assigned only when the admission actually claimed one: a *local* agent works the real
        // worktree and the catalog's record already says so, and blanking that would have the entry
        // report no checkout for an agent that has the session's own.
        if let Some(codebase_session_id) = admitted.codebase_session_id.clone() {
            record.codebase_session_id = Some(codebase_session_id);
        }

        // A roster this host could not write is an attach that did not happen, and the clone
        // claimed a moment ago is the half of it the peer has already been told to build: without
        // this the caller would be handed an error while a checkout it can no longer name kept being
        // cut on another host ("no roster entry, no half-built clone, no room membership").
        let roster = match self
            .ports
            .rosters
            .attach(&req.session_id, &session_dir, record)
        {
            Ok(roster) => roster,
            Err(e) => {
                self.ports
                    .admission
                    .withdraw(&req.session_id, &admitted, &req.session_token)
                    .await;
                return Err(e);
            }
        };
        self.ports
            .broadcast
            .broadcast(&req.session_id, &roster)
            .await;
        log::info!(
            target: "tddy_daemon::connection_service",
            "AttachSessionAgent: session {} holds {} agent(s) at rev {}",
            req.session_id,
            roster.agents.len(),
            roster.rev
        );
        Ok(Response::new(roster))
    }

    /// Detach one agent. An id the roster does not hold is `NOT_FOUND`, never a silent success.
    ///
    /// The entry is removed first and the checkout torn down after, in that order: a teardown that
    /// ran first and then failed to remove the entry would leave the roster naming a checkout that
    /// is gone, which is the state a prompt is served from.
    async fn detach_session_agent(
        &self,
        request: Request<DetachSessionAgentRequest>,
    ) -> Result<Response<SessionAgentRoster>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        let detached = self
            .ports
            .rosters
            .entry(&req.session_id, &session_dir, &req.agent_id)?;
        let roster = self
            .ports
            .rosters
            .detach(&req.session_id, &session_dir, &req.agent_id)?;
        self.cancel_conversations_with(&req.session_token, &req.session_id, &req.agent_id)
            .await;
        // Forgotten rather than set to "no conversation": the agent is off the roster, and a record
        // left behind would have a re-attach show the previous attachment's last activity as this
        // one's.
        self.ports
            .rosters
            .activity()
            .forget(&req.session_id, &req.agent_id);

        // The clone survives while another agent on that host still reads it — two agents on one
        // host share one checkout, so the last one out is what removes it.
        if let Some(record) = detached.filter(|r| r.codebase_session_id.is_some()) {
            let still_used = !self
                .ports
                .rosters
                .agents_owned_by(&req.session_id, &session_dir, &record.daemon_instance_id)?
                .is_empty();
            if !still_used {
                let codebase_session_id = record
                    .codebase_session_id
                    .clone()
                    .expect("filtered to entries naming a clone");
                // The entry is already gone and persisted by now, so the refusal says so: a message
                // that read as "the agent was left attached, retry" would send an operator into a
                // retry that answers NOT_FOUND while the checkout stays exactly where it is.
                if let Err(e) = self
                    .ports
                    .admission
                    .tear_down(
                        &req.session_id,
                        &record.daemon_instance_id,
                        &codebase_session_id,
                        &req.session_token,
                    )
                    .await
                {
                    self.ports
                        .broadcast
                        .broadcast(&req.session_id, &roster)
                        .await;
                    return Err(Status {
                        code: e.code(),
                        message: format!(
                            "agent '{}' was detached from session '{}' (rev {}), but its clone \
                             could not be removed: {}. Retrying the detach reports NOT_FOUND — the \
                             checkout has to be deleted where it is.",
                            req.agent_id,
                            req.session_id,
                            roster.rev,
                            e.message()
                        ),
                    });
                }
            }
        }

        self.ports
            .broadcast
            .broadcast(&req.session_id, &roster)
            .await;
        log::info!(
            target: "tddy_daemon::connection_service",
            "DetachSessionAgent: session {} holds {} agent(s) at rev {}",
            req.session_id,
            roster.agents.len(),
            roster.rev
        );
        Ok(Response::new(roster))
    }

    async fn list_session_agents(
        &self,
        request: Request<ListSessionAgentsRequest>,
    ) -> Result<Response<SessionAgentRoster>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        let roster = self.ports.rosters.snapshot(&req.session_id, &session_dir)?;
        Ok(Response::new(roster))
    }

    type StreamSessionAgentsStream = MpscResultStream<SessionAgentRoster>;

    /// The roster, now and on every change.
    ///
    /// The first frame is the current snapshot, taken with the subscription under one lock, so a
    /// late subscriber — the in-jail `tddy-tools` reconnecting, a browser tab opening — needs no
    /// separate priming read and cannot miss a change published between the two.
    async fn stream_session_agents(
        &self,
        request: Request<StreamSessionAgentsRequest>,
    ) -> Result<Response<Self::StreamSessionAgentsStream>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        let (snapshot, mut published) = self
            .ports
            .rosters
            .subscribe(&req.session_id, &session_dir)?;

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        // The roster this subscription has last sent, re-sent whenever the keepalive cadence elapses
        // with nothing published. A quiet roster still has to talk — see
        // [`crate::ports::SessionAgentPorts::roster_keepalive`]. It tracks the last frame *sent*
        // rather than the opening snapshot, so a subscriber that reads only a keepalive is never
        // told a superseded roster is the current one.
        let mut last_sent = snapshot;
        if tx.send(Ok(last_sent.clone())).is_err() {
            return Err(Status::internal(
                "StreamSessionAgents: the subscriber went away before its first frame",
            ));
        }
        let session_id = req.session_id.clone();
        let keepalive = self.ports.roster_keepalive;
        tokio::spawn(async move {
            loop {
                match tokio::time::timeout(keepalive, published.recv()).await {
                    Ok(Ok(roster)) => {
                        last_sent = roster;
                        if tx.send(Ok(last_sent.clone())).is_err() {
                            break;
                        }
                    }
                    // Every frame is a whole roster, so a subscriber that fell behind is brought
                    // fully current by the next one — the dropped frames carried nothing the
                    // survivor does not also carry.
                    Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(missed))) => {
                        log::debug!(
                            target: "tddy_daemon::connection_service",
                            "StreamSessionAgents: subscriber to session {session_id} fell {missed} \
                             snapshot(s) behind; the next one supersedes them"
                        );
                    }
                    Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => break,
                    // Nothing changed for a whole cadence. Re-send, which also gives this task its
                    // only chance to notice a subscriber that went away: without a frame to fail on,
                    // it would park on a roster nobody changes for the life of the process.
                    Err(_) => {
                        if tx.send(Ok(last_sent.clone())).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Response::new(MpscResultStream::from(rx)))
    }

    /// Open a conversation with one roster agent.
    ///
    /// A local entry gets a turn loop in this process; a remote entry gets a routing record and the
    /// same call forwarded to its owning daemon. The caller cannot tell which happened, which is the
    /// property that makes remote agents usable at all (PRD AC28).
    ///
    /// A clone that is still being built refuses the open naming its state. Queuing it would make a
    /// 90-second `git clone` look like a hung agent, and serving it would read an empty checkout and
    /// report "not found" for a file that is simply not there yet (AC33).
    async fn open_agent_conversation(
        &self,
        request: Request<OpenAgentConversationRequest>,
    ) -> Result<Response<OpenAgentConversationResponse>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        // Caller-chosen where offered, so an open that times out still leaves the caller able to
        // name — and therefore cancel — whatever this host built.
        let conversation_id = match req.conversation_id.trim().is_empty() {
            true => uuid::Uuid::now_v7().to_string(),
            false => req.conversation_id.trim().to_string(),
        };
        // The empty string is how the wire spells "no override" — proto3 cannot tell an unset
        // string from an empty one — so it maps to the def's own prompt. Anything else is the
        // caller's, verbatim, and a blank-but-not-empty one is refused rather than read as absent.
        let system_prompt = Some(req.system_prompt.as_str()).filter(|prompt| !prompt.is_empty());
        tddy_discovery_api::api::subagent::refuse_blank_system_prompt(system_prompt)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;

        // What an open that fails leaves behind — a headless launch's approval route and files — is
        // removed, unless the conversation reaches the table. Not armed for an id already open: a
        // failed second open must not strip the open conversation's route.
        let opening = (!self.ports.conversations.contains(&conversation_id).await)
            .then(|| OpeningConversation::of(&self.ports.sessions, &conversation_id));
        // This host *owns* the agent: the session is another daemon's, its roster is over there,
        // and the def is here. Resolving it against a roster this host does not hold would report
        // a session that legitimately is not here as the reason an agent it does own cannot answer.
        let owned = self
            .ports
            .sessions
            .open_owned(&req.session_id, &req.agent_id, system_prompt)
            .await?;
        let conversation = match owned {
            Some(session) => self.local_conversation(
                &req.session_id,
                &req.agent_id,
                &session_dir,
                &conversation_id,
                session,
            )?,
            None => {
                let record = self
                    .ports
                    .rosters
                    .entry(&req.session_id, &session_dir, &req.agent_id)?
                    .ok_or_else(|| {
                        Status::invalid_argument(format!(
                            "agent '{}' is not attached to session '{}'",
                            req.agent_id, req.session_id
                        ))
                    })?;
                match record.daemon_instance_id == self.ports.local_instance_id {
                    true => {
                        let session = self
                            .ports
                            .sessions
                            .open_local(
                                &req.session_id,
                                &conversation_id,
                                &session_dir,
                                &record,
                                &req.session_token,
                                system_prompt,
                            )
                            .await?;
                        self.local_conversation(
                            &req.session_id,
                            &record.agent_id,
                            &session_dir,
                            &conversation_id,
                            session,
                        )?
                    }
                    false => {
                        self.ports
                            .sessions
                            .refuse_unready_clone(&req.session_id, &record)?;
                        self.ports
                            .sessions
                            .refuse_departed_owner(&record.daemon_instance_id)
                            .await?;
                        self.ports
                            .peers
                            .open(&req, &record.daemon_instance_id, &conversation_id)
                            .await?;
                        AgentConversation::Remote {
                            session_id: req.session_id.clone(),
                            agent_id: record.agent_id.clone(),
                            daemon_instance_id: record.daemon_instance_id.clone(),
                        }
                    }
                }
            }
        };
        self.ports
            .conversations
            .insert(conversation_id.clone(), conversation)
            .await;
        if let Some(opening) = opening {
            opening.opened();
        }
        // Open, not running: the conversation exists and has been asked nothing. This is also the
        // first moment an entry stops reporting UNSPECIFIED, which is what a reader needs to tell
        // "attached and reachable" from "attached, and this daemon has never heard from it".
        self.note_agent_activity(
            &req.session_id,
            &session_dir,
            &req.agent_id,
            ManagedAgentState::Open,
            "conversation opened",
        );
        Ok(Response::new(OpenAgentConversationResponse {
            conversation_id,
        }))
    }

    type PromptAgentConversationStream = MpscResultStream<AgentConversationChunk>;

    /// Prompt an open conversation, streaming the agent's answer back.
    ///
    /// Both variants end with exactly one `last` frame carrying the stop reason, so a consumer never
    /// has to distinguish "said nothing" from "nothing arrived", and a stream that ends without one
    /// was truncated rather than completed.
    async fn prompt_agent_conversation(
        &self,
        request: Request<PromptAgentConversationRequest>,
    ) -> Result<Response<Self::PromptAgentConversationStream>, Status> {
        self.take_a_turn(TurnOnAConversation::Prompt(request.into_inner()))
            .await
    }

    type ResumeAgentConversationStream = MpscResultStream<AgentConversationChunk>;

    /// Take a turn on an open conversation without asking it anything new.
    ///
    /// The same turn, the same frames and the same routing as
    /// [`Self::prompt_agent_conversation`] — literally, because both build one
    /// [`TurnRequest`] and hand it to [`Self::take_a_turn`]. Two handlers over one
    /// implementation rather than two implementations: a resume that drifted from a prompt in how
    /// it locks the conversation, stamps the roster or frames its answer would be a second set of
    /// those behaviours to get wrong.
    ///
    /// A rewind to a message the conversation does not hold fails the turn naming the id; it is
    /// never served as a continue from the end, which is the opposite of what the caller asked
    /// for.
    async fn resume_agent_conversation(
        &self,
        request: Request<ResumeAgentConversationRequest>,
    ) -> Result<Response<Self::ResumeAgentConversationStream>, Status> {
        self.take_a_turn(TurnOnAConversation::Resume(request.into_inner()))
            .await
    }

    /// Cancel an open conversation — or, when the request asks to keep it, only its running turn.
    ///
    /// An id nothing holds is `NOT_FOUND`, never a silent success — a caller told a turn was
    /// cancelled when it is still running would go on to read a stale answer. A conversation open on
    /// another session is `NOT_FOUND` too, worded the same: the caller is authenticated for
    /// `session_id` only.
    ///
    /// `keep_conversation` keeps the conversation open when its agent can cancel a turn on its own
    /// (a coding agent's `session/cancel`); any other conversation is closed, and the answer says
    /// which happened.
    async fn cancel_agent_conversation(
        &self,
        request: Request<CancelAgentConversationRequest>,
    ) -> Result<Response<CancelAgentConversationResponse>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        // The actor a request the cancel ends is recorded as answered by: the main agent over its own token, otherwise
        // the user the token authenticates. Read before the conversation is removed, so a caller that cannot be named
        // removes nothing.
        let cancelled_by = self.ports.sessions.answerer(&req.session_token)?.name();
        if req.keep_conversation {
            match self
                .ports
                .conversations
                .turn_cancel_route(&req.session_id, &req.conversation_id)
                .await
            {
                None => return Err(conversation_not_open(&req)),
                Some(TurnCancelRoute::Local {
                    cancelling,
                    recorder,
                    answering,
                }) => {
                    return cancel_local_turn(
                        &req,
                        &cancelled_by,
                        cancelling.as_ref(),
                        &recorder,
                        answering.as_deref(),
                    )
                    .await;
                }
                Some(TurnCancelRoute::Remote(daemon_instance_id)) => {
                    return self.cancel_remote_turn(&req, &daemon_instance_id).await;
                }
                // A turn that cannot be cancelled on its own ends with its conversation.
                Some(TurnCancelRoute::Close) => {}
            }
        }
        let removed = self
            .ports
            .conversations
            .remove_on(&req.session_id, &req.conversation_id)
            .await;
        if let Some(conversation) = removed.as_ref() {
            // Back to "asked nothing", whichever daemon ran the loop: the conversation is gone, so
            // an agent left reporting a turn in flight would be one nothing can ever finish.
            self.note_agent_activity(
                &req.session_id,
                &session_dir,
                conversation.agent_id(),
                ManagedAgentState::NoConversation,
                "conversation cancelled",
            );
        }
        match removed {
            None => Err(conversation_not_open(&req)),
            Some(AgentConversation::Local {
                closed,
                recorder,
                answering,
                ..
            }) => {
                // The request the turn holds is recorded as answered by whoever cancelled the conversation, before
                // the turn is interrupted: nothing else records a request whose turn the cancel ends.
                let recorded = match answering.as_deref() {
                    Some(answering) => {
                        record_cancelled_request(&recorder, answering, &cancelled_by).await
                    }
                    None => Ok(()),
                };
                // A turn already in flight is interrupted rather than left to finish: the caller has
                // been told the conversation is cancelled, and an answer arriving afterwards would
                // be one it has no reason to expect. It is interrupted even when its request could not be recorded.
                closed.notify_one();
                self.ports
                    .sessions
                    .conversation_closed(&req.conversation_id);
                recorded
                    .map(|()| {
                        Response::new(CancelAgentConversationResponse {
                            conversation_kept: false,
                        })
                    })
                    .map_err(|e| {
                        Status::internal(format!(
                            "conversation '{}' was cancelled, but {e}",
                            req.conversation_id
                        ))
                    })
            }
            Some(AgentConversation::Remote {
                daemon_instance_id, ..
            }) => {
                // The owner authenticates the same token and records the actor from it, so none is sent.
                self.ports
                    .peers
                    .cancel(
                        &req.session_token,
                        &req.session_id,
                        &daemon_instance_id,
                        &req.conversation_id,
                        false,
                    )
                    .await?;
                Ok(Response::new(CancelAgentConversationResponse {
                    conversation_kept: false,
                }))
            }
        }
    }

    /// The owning daemon telling this one how its clone is doing.
    ///
    /// Pushed rather than polled because only the daemon holding the checkout can say any of it, and
    /// accepted only for a clone this host actually asked that daemon for — the report is what
    /// authorizes an entry to start serving prompts.
    ///
    /// Authenticated first, and that is not ceremony: the (session, daemon, clone) triple the store
    /// matches on is published in the session's `session.agents` broadcast, so on the triple alone
    /// any participant that saw a roster frame could report a still-provisioning clone READY and
    /// have the next prompt served from an empty checkout.
    ///
    /// TODO(session-agent-roster): also bind the report to the *reporting participant*. The verified
    /// LiveKit participant identity is known at the transport but is not carried into
    /// `RequestMetadata` — `sender_identity` there is taken from the request envelope, which the
    /// sender writes itself, so checking `daemon_instance_id` against it would look like a check
    /// while refusing nothing.
    async fn report_agent_clone_state(
        &self,
        request: Request<ReportAgentCloneStateRequest>,
    ) -> Result<Response<ReportAgentCloneStateResponse>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        // An unrecognised state number becomes `Unspecified`, which the store's own checks refuse.
        // Defaulting it to a real state would let a garbled report mark a checkout ready.
        let state = tddy_service_interface::proto::session_agents_svc::AgentCloneState::try_from(
            req.clone_state,
        )
        .unwrap_or(tddy_service_interface::proto::session_agents_svc::AgentCloneState::Unspecified);
        self.ports
            .clones
            .record_report(&crate::session_agent_clone::AgentCloneReport {
                session_id: req.session_id.clone(),
                daemon_instance_id: req.daemon_instance_id.clone(),
                codebase_session_id: req.codebase_session_id.clone(),
                state,
                error: req.clone_error.clone(),
                worktree_path: Some(req.worktree_path.clone())
                    .filter(|p| !p.is_empty())
                    .map(std::path::PathBuf::from),
                divergences: req.divergences.clone(),
            })?;
        log::info!(
            target: "tddy_daemon::connection_service",
            "ReportAgentCloneState: daemon {} reports session {}'s clone {} as {state:?}{}",
            req.daemon_instance_id,
            req.session_id,
            req.codebase_session_id,
            match req.divergences.len() {
                0 => String::new(),
                n => format!(" with {n} divergence(s)"),
            }
        );
        for divergence in &req.divergences {
            log::error!(
                target: "tddy_daemon::connection_service",
                "session {}'s clone on daemon {} diverged and was reconciled: {divergence}",
                req.session_id,
                req.daemon_instance_id
            );
        }
        // Republished *and* broadcast: a clone finishing moves what every reader sees without
        // moving `rev`, so a subscriber that only heard about `rev` changes would show
        // `provisioning` until the next attach, which may never come.
        if let Err(e) = self.ports.rosters.republish(&req.session_id, &session_dir) {
            log::warn!(
                target: "tddy_daemon::connection_service",
                "could not republish session {}'s roster to its subscribers: {}",
                req.session_id,
                e.message()
            );
            return Ok(Response::new(ReportAgentCloneStateResponse {}));
        }
        if let Ok(roster) = self.ports.rosters.snapshot(&req.session_id, &session_dir) {
            self.ports
                .broadcast
                .broadcast(&req.session_id, &roster)
                .await;
        }
        Ok(Response::new(ReportAgentCloneStateResponse {}))
    }

    /// An agent whose turn loop runs in the jail, telling this host what that loop is doing.
    ///
    /// The daemon infers a status from the conversation RPCs for every agent whose loop it runs. An
    /// agent the in-jail `tddy-tools` was *seeded* with runs its loop there instead, and this host
    /// is never asked to open anything — so without this report the row would sit at UNSPECIFIED for
    /// an agent that is demonstrably working.
    ///
    /// Two things are checked here, and each is a way the roster could otherwise be made to lie —
    /// the third, that the report reached the daemon holding the roster at all, is the routing
    /// preamble the daemon keeps:
    ///
    /// - **The agent must be attached.** An id the roster does not hold is `NOT_FOUND`, so an
    ///   in-jail registry that has gone stale cannot put a row on a roster an operator emptied.
    /// - **Only a conversation state is accepted.** `CONNECTING` and `ERROR` describe the checkout,
    ///   which this daemon measures itself and which outranks the conversation at snapshot time; a
    ///   reporter allowed to send them could hide a broken clone behind a cheerful conversation.
    ///
    /// Authenticated as `ReportAgentCloneState` is, and for the same reason: the (session, agent)
    /// pair is published in the `session.agents` broadcast, so on the pair alone any participant
    /// that saw a frame could park an agent at RUNNING for ever.
    async fn report_agent_conversation_state(
        &self,
        request: Request<ReportAgentConversationStateRequest>,
    ) -> Result<Response<ReportAgentConversationStateResponse>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        if self
            .ports
            .rosters
            .entry(&req.session_id, &session_dir, &req.agent_id)?
            .is_none()
        {
            return Err(Status::not_found(format!(
                "agent '{}' is not attached to session '{}', so there is no row to report on",
                req.agent_id, req.session_id
            )));
        }

        let status = tddy_service_interface::proto::types::SessionAgentStatus::try_from(req.status)
            .unwrap_or(tddy_service_interface::proto::types::SessionAgentStatus::Unspecified);
        let state = crate::session_agent_status::reported_state(status).ok_or_else(|| {
            Status::invalid_argument(format!(
                "{status:?} is not a conversation state: CONNECTING and ERROR describe the \
                 checkout, which this daemon measures itself, and UNSPECIFIED claims nothing"
            ))
        })?;

        self.note_agent_activity(
            &req.session_id,
            &session_dir,
            &req.agent_id,
            state,
            &req.summary,
        );
        Ok(Response::new(ReportAgentConversationStateResponse {}))
    }

    /// Answer a coding subagent's permission request the main agent deferred to the user.
    ///
    /// Authenticated first, as the neighbouring handlers are. The conversation must be open on the
    /// session the request names: a conversation id is host-wide, so an id another session opened is
    /// refused as not held rather than answered.
    ///
    /// A conversation whose turn loop runs on another daemon is answered there: that daemon holds the
    /// parked request, so this one forwards the answer through the peers port and returns the answer
    /// the owner recorded, or the refusal it gave. A conversation run here must be one whose session
    /// parks permission requests, and the request must have been handed to the user by the turn holding
    /// it: a request the main agent keeps is the main agent's to answer, and is refused here.
    ///
    /// The answer is recorded under the caller's GitHub login, and the session agent's own token is refused
    /// `PERMISSION_DENIED` before anything is routed: the main agent answers through `subagent_resume`. The first
    /// answer to a request wins:
    /// a second is refused naming who answered first. The answer reaches the parked request through the
    /// handle captured when the conversation opened, not through the conversation's lock, so it is
    /// delivered while the deferred turn is still waiting on it.
    async fn answer_agent_permission(
        &self,
        request: Request<AnswerAgentPermissionRequest>,
    ) -> Result<Response<AnswerAgentPermissionResponse>, Status> {
        let req = request.into_inner();
        let session_dir = self.session_dir(&req.session_token, &req.session_id)?;
        // The user's login, and the refusal of the agent's own token, before anything is routed or forwarded.
        let login = self.ports.sessions.github_user(&req.session_token)?;
        let route = self
            .ports
            .conversations
            .answer_route_for(&req.session_id, &req.conversation_id)
            .await
            .ok_or_else(|| {
                Status::not_found(format!(
                    "conversation '{}' is not open on session '{}'",
                    req.conversation_id, req.session_id
                ))
            })?;
        let answering = match route {
            AnswerRoute::Remote(owner) => {
                return self
                    .ports
                    .peers
                    .answer_permission(&req.session_token, &req.session_id, &owner, &req)
                    .await
                    .map(Response::new);
            }
            AnswerRoute::Local(Some(answering)) => answering,
            AnswerRoute::Local(None) => {
                return Err(Status::failed_precondition(format!(
                    "conversation '{}' has no permission requests to answer on session '{}'",
                    req.conversation_id, req.session_id
                )));
            }
        };
        if !answering.deferred_to_user(&req.request_id) {
            return Err(Status::failed_precondition(format!(
                "permission request '{}' of conversation '{}' was not handed to the user, so the user may not answer it",
                req.request_id, req.conversation_id
            )));
        }
        let answer = answer_of(&req)?;
        answering
            .answer_as(&answer, AnsweredBy::User(login.clone()))
            .map_err(Status::failed_precondition)?;
        // The turn holding the request is no longer waiting on the user: its status row says so.
        conversation_status::record(
            &*self.ports.fs,
            &*self.ports.activity,
            &session_dir,
            &req.session_id,
            &req.conversation_id,
            ConversationStatus::Running,
        );
        Ok(Response::new(AnswerAgentPermissionResponse {
            answered_by: login,
        }))
    }
}

/// Claim `session` for a turn that delivers a main-agent permission answer, without waiting for it.
///
/// A turn already holding the session may be the one waiting on this very request: a request handed to
/// the user keeps its turn open until it is answered. Waiting for the session would queue the answer
/// behind the turn it has to release, so the answer is delivered through the conversation's answering
/// handle instead, and the call is refused as delivered. The turn holding the request carries on, and its
/// outcome goes to the call that deferred the request. A refusal of the answer itself (no such pending
/// request, or one already answered) is returned as it is.
///
/// Where nothing holds the session the claim is taken, and the answer runs as any turn's does.
fn claim_for_answer(
    session: &Arc<tokio::sync::Mutex<Box<dyn SubagentSession>>>,
    answering: &dyn PermissionAnswering,
    answer: &PermissionAnswer,
    delivered: impl FnOnce(),
) -> Result<tokio::sync::OwnedMutexGuard<Box<dyn SubagentSession>>, Status> {
    match Arc::clone(session).try_lock_owned() {
        Ok(guard) => Ok(guard),
        Err(_) => {
            answering
                .answer_as(answer, AnsweredBy::MainAgent)
                .map_err(Status::failed_precondition)?;
            delivered();
            Err(Status::failed_precondition(
                crate::permission_wire::answer_delivered_while_held(answer.request_id()),
            ))
        }
    }
}

/// The answer an `AnswerAgentPermission` carries: one of the request's options, or cancelled. Exactly
/// one of the two; anything else is refused, as the tools layer refuses it.
fn answer_of(req: &AnswerAgentPermissionRequest) -> Result<PermissionAnswer, Status> {
    match (req.option_id.is_empty(), req.cancelled) {
        (false, false) => Ok(PermissionAnswer::Selected {
            request_id: req.request_id.clone(),
            option_id: req.option_id.clone(),
        }),
        (true, true) => Ok(PermissionAnswer::Cancelled {
            request_id: req.request_id.clone(),
        }),
        (false, true) => Err(Status::invalid_argument(
            "an answer names an optionId or cancelled, not both",
        )),
        (true, false) => Err(Status::invalid_argument(
            "an answer names one of the request's optionId, or cancelled: true",
        )),
    }
}

impl SessionAgentServiceImpl {
    /// Forward a cancel of only the running turn to the daemon whose loop runs the conversation. Its
    /// routing record here is kept exactly when the owner kept the conversation.
    async fn cancel_remote_turn(
        &self,
        req: &CancelAgentConversationRequest,
        daemon_instance_id: &str,
    ) -> Result<Response<CancelAgentConversationResponse>, Status> {
        // The owner authenticates the same token and records the actor from it, so none is sent.
        let kept = self
            .ports
            .peers
            .cancel(
                &req.session_token,
                &req.session_id,
                daemon_instance_id,
                &req.conversation_id,
                true,
            )
            .await?;
        if !kept {
            self.ports
                .conversations
                .remove_on(&req.session_id, &req.conversation_id)
                .await;
        }
        Ok(Response::new(CancelAgentConversationResponse {
            conversation_kept: kept,
        }))
    }

    /// Close every open conversation with `agent_id` — what a detach does.
    ///
    /// A conversation whose loop runs on another daemon is cancelled *there* as well as forgotten
    /// here, and a failure to reach that daemon is loud and non-fatal: the entry is already gone
    /// here, so failing the detach would leave the roster and the conversation map disagreeing about
    /// an agent that is no longer on it.
    async fn cancel_conversations_with(
        &self,
        session_token: &str,
        session_id: &str,
        agent_id: &str,
    ) {
        let closed = self
            .ports
            .conversations
            .close_every_conversation_with(session_id, agent_id)
            .await;
        for conversation_id in &closed.local {
            self.ports.sessions.conversation_closed(conversation_id);
        }
        if closed.remote.is_empty() {
            return;
        }
        // A detach is the caller's own action: the owner records the actor from the token each cancel carries.
        for (daemon_instance_id, conversation_id) in closed.remote {
            let cancelled = self
                .ports
                .peers
                .cancel(
                    session_token,
                    session_id,
                    &daemon_instance_id,
                    &conversation_id,
                    false,
                )
                .await
                .map_err(|e| e.message().to_string());
            if let Err(e) = cancelled {
                log::error!(
                    target: "tddy_daemon::connection_service",
                    "could not cancel conversation {conversation_id} with '{agent_id}' on daemon \
                     {daemon_instance_id} ({e}); its turn loop may still be running there",
                );
            }
        }
    }
}

/// A conversation this host is opening. Dropped before [`Self::opened`] — the open failed, or its
/// caller went away mid-open — it closes the conversation's id with the host, which removes what a
/// headless launch planned for it: its approval route and its files.
struct OpeningConversation {
    sessions: Arc<dyn AgentSessions>,
    conversation_id: String,
    opened: bool,
}

impl OpeningConversation {
    fn of(sessions: &Arc<dyn AgentSessions>, conversation_id: &str) -> Self {
        Self {
            sessions: Arc::clone(sessions),
            conversation_id: conversation_id.to_string(),
            opened: false,
        }
    }

    /// The conversation is in the table: what was planned for it is its own now, and its close removes it.
    fn opened(mut self) {
        self.opened = true;
    }
}

impl Drop for OpeningConversation {
    fn drop(&mut self) {
        if !self.opened {
            self.sessions.conversation_closed(&self.conversation_id);
        }
    }
}

/// The refusal for a cancel naming a conversation that is not open on the caller's session — unknown
/// here, closed, or another session's: the three read alike, so an id says nothing about another
/// session's conversations.
fn conversation_not_open(req: &CancelAgentConversationRequest) -> Status {
    Status::not_found(format!(
        "conversation '{}' is not open on session '{}'",
        req.conversation_id, req.session_id
    ))
}

/// Cancel only the running turn of a conversation whose loop runs here, keeping it open. The request
/// the turn holds is recorded as answered by whoever cancelled, as a close records it; then the turn
/// is cancelled, which answers that request `Cancelled` to the agent and waits for the turn to end.
async fn cancel_local_turn(
    req: &CancelAgentConversationRequest,
    cancelled_by: &str,
    cancelling: &dyn TurnCancelling,
    recorder: &ConversationRecorder,
    answering: Option<&dyn PermissionAnswering>,
) -> Result<Response<CancelAgentConversationResponse>, Status> {
    let recorded = match answering {
        Some(answering) => record_cancelled_request(recorder, answering, cancelled_by).await,
        None => Ok(()),
    };
    // Cancelled even when its request could not be recorded: the caller asked for the turn to stop.
    cancelling.cancel_turn().await.map_err(|e| {
        Status::internal(format!(
            "conversation '{}': its turn could not be cancelled: {e}",
            req.conversation_id
        ))
    })?;
    recorded
        .map(|()| {
            Response::new(CancelAgentConversationResponse {
                conversation_kept: true,
            })
        })
        .map_err(|e| {
            Status::internal(format!(
                "conversation '{}': its turn was cancelled, but {e}",
                req.conversation_id
            ))
        })
}

/// Record the permission request a cancelled conversation still holds as answered by `cancelled_by`, the way a
/// request answered while its turn runs is recorded, and complete the conversation's status row when the request was
/// held for the user. `Err` names what was not recorded; a cancel whose caller has no login records nothing, so it refuses.
async fn record_cancelled_request(
    recorder: &ConversationRecorder,
    answering: &dyn PermissionAnswering,
    cancelled_by: &str,
) -> Result<(), String> {
    let Some(request) = answering.pending_request() else {
        return Ok(());
    };
    if cancelled_by.trim().is_empty() {
        return Err(format!(
            "permission request '{}' is pending, and the cancel's caller has no login to record it as answered by",
            request.request_id
        ));
    }
    let deferred = answering.deferred_to_user(&request.request_id);
    let answer = PermissionAnswer::Cancelled {
        request_id: request.request_id.clone(),
    };
    let frame = answered_frame(&request, deferred, cancelled_by, &answer, now_unix_ms());
    recorder.record_after_streamed(frame).await.map_err(|e| {
        format!(
            "permission request '{}' could not be recorded: {e}",
            request.request_id
        )
    })?;
    if deferred {
        recorder.note_status(ConversationStatus::Completed);
    }
    Ok(())
}
