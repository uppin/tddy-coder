//! `CodingAgentSession` — a `SubagentSession` whose turns a coding agent takes, over ACP or headless.

pub(crate) mod cancel;
mod message_shape;
mod subagent_session;
mod turn_rules;

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tddy_agent_backend::adapters::PreparedAcpHooks;
use tddy_agent_backend::{
    AcpAgentCommand, AcpConversation, AcpDriver, AcpTurnEnd, AcpUpdate, AcpUpdateSink,
    ConversationDriver, HeadlessCommand, HeadlessDriver, OpenSession,
};
use tddy_discovery::openai::TokenUsage;
use tddy_discovery::subagent::{
    preview_of, AnsweredBy, ContentBlock, MessageDescriptor, MessageId, PermissionAnswering,
    PermissionRequestView, PromptOutcome, SubagentError, TurnRequest,
};
use tokio::sync::broadcast;
use tokio::sync::Mutex as AsyncMutex;

use crate::parked_permissions::{nothing_pending_to_defer, ParkedPermissions};
use crate::permission_records::record_answer;
use crate::session::cancel::CancelHandle;
use crate::session::message_shape::collect_tool_calls;
use crate::session::message_shape::MessageShape;
use crate::session::turn_rules::refused_while_pending;
use crate::session::turn_rules::stop_reason_of;

/// The prompt a conversation is answering, shared with its cancel handles. A turn holds the slot
/// for as long as it runs, so a cancel waits for the turn to end before it returns.
type InFlightSlot = AsyncMutex<Option<InFlightPrompt>>;

/// How far a subscriber to a coding agent's updates may fall behind before it misses some.
const UPDATE_STREAM_CAPACITY: usize = 1024;

/// One conversation with a coding agent: an ACP session over one agent process, or a headless CLI
/// conversation that resumes its CLI's own session turn by turn.
///
/// A turn is one `session/prompt` (ACP) or one CLI invocation (headless); its outcome carries the
/// agent's text, `end_turn` / `cancelled` / …, and one message descriptor per tool call the turn
/// made. A permission request the agent raises pauses the turn: it ends with
/// [`StopReason::PermissionRequested`] and the request, and the prompt stays in flight until a later
/// turn answers the request and the agent finishes. A request the caller hands to the user holds the
/// turn instead, until either side answers it. Options that act on an OpenAI-loop transcript
/// (`fromMessageId`, `correction`, `replacement`, `yieldConditions`, `maxTurns`) are refused with
/// [`SubagentError::unsupported_by_coding_agent`].
///
/// Dropping the session drops its conversation, which terminates the agent process (or the CLI turn
/// in flight).
pub struct CodingAgentSession {
    conversation: Arc<dyn ConversationDriver>,
    /// The ACP conversation `conversation` is, when this session runs over ACP: its driver reports
    /// the agent process id. `None` for a headless session, whose CLI runs once per turn.
    acp: Option<Arc<AcpConversation>>,
    permissions: Arc<ParkedPermissions>,
    /// The hooks the agent's launch prepared, held for exactly this session's lifetime: they own
    /// whatever the launch wrote for the agent. `None` for a headless session.
    _launch_hooks: Option<PreparedAcpHooks>,
    /// The prompt the agent is still answering, held across the turns a permission request pauses
    /// it for. `None` when no prompt is in flight.
    in_flight: Arc<InFlightSlot>,
    model: String,
    /// The ordinal the next message id is minted from.
    next_ordinal: u64,
    /// Each turn's question and answer, oldest first, for [`SubagentSession::tail`].
    history: Vec<String>,
    /// Receives every update of every later turn as it streams; set by [`Self::record_updates_with`].
    recorder: Option<AcpUpdateSink>,
    /// Every update of every turn as it streams, for [`SubagentSession::updates`]. Each update goes
    /// here alongside the recorder and the turn's own list, so all of them see the same stream.
    update_stream: broadcast::Sender<AcpUpdate>,
    /// How this conversation's totals are read: its agent's usage binding and what it resolves
    /// against. `None` reports no usage ([`SubagentSession::cumulative_usage`]).
    usage_reading: Option<UsageReading>,
}

/// A conversation's usage binding and the context it resolves against — the same evaluation the
/// session's usage stream runs for the conversation, so the totals agree with its row.
#[derive(Debug, Clone)]
pub struct UsageReading {
    /// The agent's `usage:` binding.
    pub section: tddy_usage::UsageSection,
    /// The paths the binding's templates resolve against; `conversation_id` names this
    /// conversation.
    pub ctx: tddy_usage::UsageContext,
    /// The filesystem port the usage files are read through.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl UsageReading {
    /// This conversation's own row, summed over every source of the binding. Zero while no usage has
    /// been written.
    pub(crate) fn totals(&self) -> tddy_discovery::openai::TokenUsage {
        tddy_usage::account_on(&*self.fs, &self.section, &self.ctx)
            .into_iter()
            .find(|row| Some(&row.id) == self.ctx.conversation_id.as_ref())
            .map(|row| tddy_discovery::openai::TokenUsage {
                input_tokens: row.input_tokens,
                output_tokens: row.output_tokens,
            })
            .unwrap_or_default()
    }
}

/// One `session/prompt` the session has sent and has not yet seen end.
struct InFlightPrompt {
    /// The text the prompt was sent with.
    prompt: String,
    /// Every update the prompt has produced so far, in order; described once the prompt ends.
    updates: Arc<Mutex<Vec<AcpUpdate>>>,
    /// The sink the prompt's updates go to. A turn that holds a permission request writes the request's records
    /// through it too, as the agent's own updates are written.
    sink: AcpUpdateSink,
    /// The prompt's result. It is polled by whoever holds the slot, and is not polled between turns.
    ended: Pin<Box<dyn Future<Output = Result<AcpTurnEnd, SubagentError>> + Send>>,
    /// The result, once a cancel has driven the prompt to its end. No turn was waiting to take it
    /// then, so the next turn takes it instead.
    result: Option<Result<AcpTurnEnd, SubagentError>>,
}

/// Where a prompt stands once the session has waited on it.
enum Settled {
    /// The agent is waiting on the caller's answer to this request.
    Paused(PermissionRequestView),
    /// The prompt ended, or failed to.
    Ended(Result<AcpTurnEnd, SubagentError>),
}

impl CodingAgentSession {
    /// Spawn the agent from `command`, open (or resume) its ACP session, and hold both — and
    /// `hooks`, the ones its launch prepared ([`crate::LaunchedAgent`]): the driver runs with
    /// `hooks.hooks`, the open is bracketed by `hooks.opens` (a login that failed during it is the
    /// error reported), and both are held for exactly the session's lifetime.
    pub async fn start(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        command: AcpAgentCommand,
        open: OpenSession,
        model: String,
        hooks: PreparedAcpHooks,
    ) -> Result<Self, SubagentError> {
        let permissions = Arc::new(ParkedPermissions::default());
        let driver = AcpDriver::spawn(fs, command, permissions.clone(), hooks.hooks.clone())
            .map_err(|e| SubagentError::from(format!("could not start the coding agent: {e}")))?;
        Self::opened(driver, permissions, open, model, hooks).await
    }

    /// [`Self::start`] for an agent already running behind `stream` (started by the supervisor as
    /// the session's OS user): no process of this session's own; closing the stream ends the agent.
    pub async fn start_over(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        stream: std::os::unix::net::UnixStream,
        open: OpenSession,
        model: String,
        hooks: PreparedAcpHooks,
    ) -> Result<Self, SubagentError> {
        let permissions = Arc::new(ParkedPermissions::default());
        let driver = AcpDriver::spawn_over(fs, stream, permissions.clone(), hooks.hooks.clone())
            .map_err(|e| SubagentError::from(format!("could not reach the coding agent: {e}")))?;
        Self::opened(driver, permissions, open, model, hooks).await
    }

    /// A headless conversation: `command` runs the harness's CLI once per turn, and every turn after
    /// the first resumes the session the CLI named on the first. Nothing runs until a turn is taken.
    pub async fn start_headless(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        command: HeadlessCommand,
        model: String,
    ) -> Result<Self, SubagentError> {
        let conversation: Arc<dyn ConversationDriver> = Arc::new(HeadlessDriver::new(fs, command));
        Ok(Self::with_conversation(
            conversation,
            None,
            Arc::new(ParkedPermissions::default()),
            model,
            None,
        ))
    }

    /// Open the session over `driver`, bracketed by `hooks.opens`: handed the session's directory —
    /// the one the agent works in, which is where a `codex login` the hooks run writes its authorize
    /// URL — before the open, and asked afterwards for a failure of their own, which is the error
    /// reported in place of the session error it followed.
    async fn opened(
        driver: AcpDriver,
        permissions: Arc<ParkedPermissions>,
        open: OpenSession,
        model: String,
        hooks: PreparedAcpHooks,
    ) -> Result<Self, SubagentError> {
        let opened = open_under_hooks(&driver, open, &hooks).await?;
        let acp = Arc::new(AcpConversation {
            driver,
            session_id: opened.session_id,
        });
        Ok(Self::with_conversation(
            acp.clone(),
            Some(acp),
            permissions,
            model,
            Some(hooks),
        ))
    }

    fn with_conversation(
        conversation: Arc<dyn ConversationDriver>,
        acp: Option<Arc<AcpConversation>>,
        permissions: Arc<ParkedPermissions>,
        model: String,
        launch_hooks: Option<PreparedAcpHooks>,
    ) -> Self {
        Self {
            conversation,
            acp,
            permissions,
            _launch_hooks: launch_hooks,
            in_flight: Arc::new(AsyncMutex::new(None)),
            model,
            next_ordinal: 1,
            history: Vec::new(),
            recorder: None,
            update_stream: broadcast::channel(UPDATE_STREAM_CAPACITY).0,
            usage_reading: None,
        }
    }

    /// Report this conversation's totals from `reading` — what its agent's binding finds in the
    /// files the conversation writes.
    pub fn with_usage_reading(mut self, reading: UsageReading) -> Self {
        self.usage_reading = Some(reading);
        self
    }

    /// The handle this session's turns park their permission requests on. A caller that answers
    /// those requests (the daemon) holds this handle rather than the session.
    pub fn permissions(&self) -> Arc<ParkedPermissions> {
        Arc::clone(&self.permissions)
    }

    /// Send every ACP update of every later turn to `sink`, as it streams — how a daemon-run
    /// conversation's transcript records the agent's tool calls while the turn is still running.
    /// A turn already in flight keeps the recorder it began with.
    pub fn record_updates_with(&mut self, sink: AcpUpdateSink) {
        self.recorder = Some(sink);
    }

    /// What the daemon's `AnswerAgentPermission` answers this conversation's parked request through.
    /// It is the session's own parked requests, so a user's answer and the main agent's race for the
    /// same request, and the first one wins.
    pub fn permission_answering(&self) -> Arc<dyn PermissionAnswering> {
        self.permissions.clone()
    }

    /// A handle that cancels this session's running turn without holding the session — what the
    /// conversation table holds, as [`SubagentSession::turn_canceller`], so `subagent_cancel` reaches
    /// a turn that holds the session.
    pub fn cancel_handle(&self) -> CancelHandle {
        CancelHandle {
            conversation: Arc::downgrade(&self.conversation),
            permissions: Arc::downgrade(&self.permissions),
            in_flight: Arc::downgrade(&self.in_flight),
        }
    }

    /// The agent process's id, while it runs. `None` for a headless session, whose CLI process
    /// exists only for the length of a turn.
    pub fn agent_pid(&self) -> Option<u32> {
        self.acp.as_ref().and_then(|acp| acp.driver.agent_pid())
    }

    /// One message of this turn, under the next id this conversation mints.
    fn message(&mut self, shape: MessageShape) -> MessageDescriptor {
        let id = MessageId::from_ordinal(self.next_ordinal);
        self.next_ordinal += 1;
        MessageDescriptor {
            id,
            role: shape.role,
            tool: shape.tool,
            tool_calls: shape.tool_calls,
            is_error: shape.is_error,
            preview: preview_of(&shape.preview),
            result_summary: None,
            worktree_change: None,
        }
    }

    /// The turn's messages: one per tool call, then the agent's text when it wrote any.
    fn describe_turn(&mut self, updates: Vec<AcpUpdate>, text: &str) -> Vec<MessageDescriptor> {
        let mut shapes: Vec<MessageShape> = collect_tool_calls(updates)
            .into_iter()
            .map(MessageShape::tool_call)
            .collect();
        if !text.is_empty() {
            shapes.push(MessageShape::assistant(text));
        }
        shapes
            .into_iter()
            .map(|shape| self.message(shape))
            .collect()
    }

    /// Send `prompt` as the conversation's next `session/prompt`. The prompt is sent when it is
    /// first polled, which [`settle`] does at once.
    fn begin_prompt(&self, prompt: String) -> InFlightPrompt {
        let updates = Arc::new(Mutex::new(Vec::new()));
        let sink_updates = Arc::clone(&updates);
        let recorder = self.recorder.clone();
        let stream = self.update_stream.clone();
        let sink: AcpUpdateSink = Arc::new(move |update| {
            if let Some(recorder) = &recorder {
                recorder(update.clone());
            }
            // A send with no subscriber is not an error: nothing is streaming this conversation.
            let _ = stream.send(update.clone());
            sink_updates
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(update);
        });
        let conversation = Arc::clone(&self.conversation);
        let text = prompt.clone();
        let driver_sink = Arc::clone(&sink);
        let ended = Box::pin(async move {
            conversation
                .prompt_turn(text, Some(driver_sink))
                .await
                .map_err(|e| SubagentError::from(format!("the coding agent's turn failed: {e}")))
        });
        InFlightPrompt {
            prompt,
            updates,
            sink,
            ended,
            result: None,
        }
    }

    /// Deliver the answer `request` carries, as the main agent's, before the in-flight slot is taken:
    /// the answer reaches the request it names whether or not a turn holds the slot, so it is not
    /// queued behind the turn that is waiting for it. Returns the id of the request answered, when
    /// one was. A turn carrying a prompt answers nothing here; [`Self::resume`] refuses it.
    fn deliver_main_agent_answer<'r>(
        &self,
        request: &'r TurnRequest,
    ) -> Result<Option<&'r str>, SubagentError> {
        if request.prompt_text().is_some() {
            return Ok(None);
        }
        match (
            request.permission_answer(),
            request.permission_deferred_to_user(),
        ) {
            (Some(_), Some(_)) => Err(SubagentError::from(
                "a turn cannot both answer a permission request and hand it to the user",
            )),
            (Some(answer), None) => {
                self.permissions
                    .answer_recording(answer, AnsweredBy::MainAgent)
                    .map_err(SubagentError::from)?;
                Ok(Some(answer.request_id()))
            }
            (None, _) => Ok(None),
        }
    }

    /// Check `request` against the prompt already in flight. A new prompt is refused while the turn
    /// is open, and so is a turn that asks nothing while a request is pending; each refusal names
    /// the pending request. A deferral is accepted only for the pending request it names: the turn
    /// then waits for that request's answer ([`settle`]), and the request is recorded as deferred to
    /// the user, so the user may answer it. The request accepted for deferral is returned, so the
    /// turn can record it as held for the user.
    fn resume(
        &self,
        request: &TurnRequest,
    ) -> Result<Option<PermissionRequestView>, SubagentError> {
        if request.prompt_text().is_some() {
            return Err(match self.permissions.pending() {
                Some(pending) => refused_while_pending(&pending.request_id),
                None => SubagentError::from(
                    "the coding agent's previous turn is still open: resume it before prompting again",
                ),
            });
        }
        match (
            request.permission_deferred_to_user(),
            self.permissions.pending(),
        ) {
            (Some(deferred), Some(pending)) if pending.request_id == deferred => {
                self.permissions.defer_to_user(deferred);
                Ok(Some(pending))
            }
            (Some(deferred), Some(pending)) => Err(SubagentError::from(format!(
                "permission request '{}' is the one pending; the deferral names '{deferred}'",
                pending.request_id
            ))),
            (Some(deferred), None) => Err(SubagentError::from(nothing_pending_to_defer(deferred))),
            (None, Some(pending)) => Err(refused_while_pending(&pending.request_id)),
            (None, None) => Ok(None),
        }
    }

    /// Record a turn a cancel ended in the history, as [`Self::finish`] would have, without an
    /// outcome to hand anyone.
    fn close_cancelled_turn(&mut self, mut ended: InFlightPrompt) {
        let updates = std::mem::take(&mut *ended.updates.lock().unwrap_or_else(|e| e.into_inner()));
        match ended.result.take() {
            Some(Ok(end)) => {
                if let Err(e) = self.finish(&ended.prompt, updates, end) {
                    log::warn!("the cancelled coding-agent turn could not be recorded: {e}");
                }
            }
            Some(Err(e)) => log::warn!("the cancelled coding-agent turn ended in an error: {e}"),
            None => {}
        }
    }

    /// The outcome of a prompt that ended: its stop reason, its text, and the messages it appended
    /// across every turn it took.
    fn finish(
        &mut self,
        prompt: &str,
        updates: Vec<AcpUpdate>,
        end: AcpTurnEnd,
    ) -> Result<PromptOutcome, SubagentError> {
        let stop_reason = stop_reason_of(end.stop_reason)?;
        let messages = self.describe_turn(updates, &end.text);
        self.history.push(format!("user: {}", preview_of(prompt)));
        self.history
            .push(format!("assistant: {}", preview_of(&end.text)));
        let mut outcome = PromptOutcome::new(
            stop_reason,
            vec![ContentBlock::text(end.text)],
            TokenUsage::default(),
        );
        outcome.messages = messages;
        Ok(outcome)
    }
}

async fn open_under_hooks(
    driver: &AcpDriver,
    open: OpenSession,
    hooks: &PreparedAcpHooks,
) -> Result<tddy_agent_backend::AcpSession, SubagentError> {
    let session_dir = open.cwd.clone();
    if let Some(scope) = &hooks.opens {
        scope.begin_open(Some(session_dir)).await;
    }
    let opened = driver.open_session(open).await;
    let hook_failure = match &hooks.opens {
        Some(scope) => scope.end_open().await,
        None => None,
    };
    let opened = match (opened, hook_failure) {
        (Err(_), Some(failure)) => Err(failure),
        (opened, _) => opened,
    }
    .map_err(|e| SubagentError::from(format!("could not open the coding agent: {e}")))?;
    Ok(opened)
}

/// Wait until the prompt ends, or until the agent asks for a permission request that no caller
/// has answered yet — the point at which the turn yields it. The request named `deferred` is not
/// yielded: while it is pending the turn waits for it to be answered, by the user or the caller,
/// and then carries on as usual. Its answer is recorded before anything that followed from it is
/// returned: the agent may have finished, or asked for the next request, before this looks again.
async fn settle(
    flight: &mut InFlightPrompt,
    permissions: &ParkedPermissions,
    deferred: Option<&str>,
) -> Settled {
    if let Some(result) = flight.result.take() {
        return Settled::Ended(result);
    }
    // The deferred request this turn waits on. Once its answer is recorded it is waited on no longer.
    let mut awaited = deferred;
    loop {
        record_awaited_answer(&flight.sink, permissions, &mut awaited);
        if let Some(pending) = permissions.pending() {
            if awaited != Some(pending.request_id.as_str()) {
                return Settled::Paused(pending);
            }
        }
        tokio::select! {
            ended = flight.ended.as_mut() => {
                record_awaited_answer(&flight.sink, permissions, &mut awaited);
                return Settled::Ended(ended);
            }
            () = permissions.parked() => {}
            () = permissions.resolved() => {}
        }
    }
}

/// Record the answer to the `awaited` request once it has one, and await it no longer.
fn record_awaited_answer(
    sink: &AcpUpdateSink,
    permissions: &ParkedPermissions,
    awaited: &mut Option<&str>,
) {
    if let Some(request_id) = awaited.filter(|id| permissions.answered(id).is_some()) {
        record_answer(sink, permissions, request_id);
        *awaited = None;
    }
}

#[cfg(test)]
mod settle_tests {
    //! What a turn holding a deferred request records, when everything it waits for has happened before it looks
    //! again. That is how it goes on a busy machine: the agent is faster than the waiting turn.

    use super::*;
    use tddy_agent_backend::{
        AcpStopReason, AcpToolStatus, PermissionHandler, PermissionOptionView, PermissionRequest,
    };
    use tddy_discovery::subagent::PermissionAnswer;

    /// A turn waits on several things at once and takes any that is ready, so one try proves nothing.
    const TRIES: usize = 50;

    fn a_request(title: &str) -> PermissionRequest {
        PermissionRequest {
            session_id: "session".to_string(),
            tool_call_id: title.to_string(),
            title: Some(title.to_string()),
            raw_input: None,
            kind: None,
            options: vec![PermissionOptionView {
                option_id: "allow-once".to_string(),
                name: "Allow once".to_string(),
                kind: "allow_once".to_string(),
            }],
        }
    }

    /// Requests of which the first was handed to the user and answered by them; returns its id too.
    fn a_request_answered_by_the_user() -> (ParkedPermissions, String) {
        let permissions = ParkedPermissions::default();
        let (request_id, _decision) = permissions.park(a_request("Run cargo test"));
        permissions.defer_to_user(&request_id);
        let answer = PermissionAnswer::Selected {
            request_id: request_id.clone(),
            option_id: "allow-once".to_string(),
        };
        // The agent is not waiting here, which is all an error would say: the answer is recorded.
        let _ = permissions.answer_recording(&answer, AnsweredBy::User("alice".to_string()));
        (permissions, request_id)
    }

    /// A prompt whose result is `ended`.
    fn a_prompt(
        ended: impl Future<Output = Result<AcpTurnEnd, SubagentError>> + Send + 'static,
    ) -> InFlightPrompt {
        let updates = Arc::new(Mutex::new(Vec::new()));
        let written = Arc::clone(&updates);
        InFlightPrompt {
            prompt: "Run the tests".to_string(),
            updates,
            sink: Arc::new(move |update| written.lock().expect("updates").push(update)),
            ended: Box::pin(ended),
            result: None,
        }
    }

    fn completed_records(flight: &InFlightPrompt) -> usize {
        let updates = flight.updates.lock().expect("updates");
        updates
            .iter()
            .filter(|update| {
                matches!(update, AcpUpdate::ToolCallRecord { status, .. } if *status == AcpToolStatus::Completed)
            })
            .count()
    }

    #[tokio::test]
    async fn the_users_answer_is_recorded_when_the_agent_finished_before_the_turn_looked() {
        for _ in 0..TRIES {
            // Given
            let (permissions, request_id) = a_request_answered_by_the_user();
            let mut flight = a_prompt(std::future::ready(Ok(AcpTurnEnd {
                stop_reason: AcpStopReason::EndTurn,
                text: "tests pass".to_string(),
            })));

            // When
            let settled = settle(&mut flight, &permissions, Some(&request_id)).await;

            // Then
            assert!(matches!(settled, Settled::Ended(Ok(_))));
            assert_eq!(completed_records(&flight), 1);
        }
    }

    #[tokio::test]
    async fn the_users_answer_is_recorded_when_the_agent_asked_again_before_the_turn_looked() {
        // Given
        let (permissions, request_id) = a_request_answered_by_the_user();
        let (next_id, _decision) = permissions.park(a_request("Run cargo clippy"));
        let mut flight = a_prompt(std::future::pending());

        // When
        let settled = settle(&mut flight, &permissions, Some(&request_id)).await;

        // Then
        assert!(matches!(settled, Settled::Paused(pending) if pending.request_id == next_id));
        assert_eq!(completed_records(&flight), 1);
    }
}
