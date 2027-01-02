//! `SendSessionMessage` and `ResumeSession` answered on this host (`#orchestrators` 4/11): a turn is
//! delivered by the `turn_input` the target's agent spec declares, without changing who holds its
//! terminal's control lease, and a resume is the web's Resume plus an optional first message.

use std::time::Duration;

use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;
use async_trait::async_trait;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_coding_agent_specs_api::api::TurnInputSlot;
use tddy_service_interface::proto::session::ResumeSessionRequest;
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;
use tddy_terminal_rpc_api::api::{TerminalSession, TerminalSessionStore, MAIN_TERMINAL_ID};
use tddy_tool_engine_api::api::project_home_turn::{
    ProjectHomeTurnPort, ResumeOutcome, TurnDelivery,
};
use tddy_tool_engine_api::api::typing::{TerminalTyping, TypingTerminal};
use tddy_worktree_service_rules::session_target::SessionTarget;

/// How long a resumed agent's terminal is given to draw its first screen before its first message
/// is given up on.
const RESUMED_TERMINAL_READY_TIMEOUT: Duration = Duration::from_secs(60);
const RESUMED_TERMINAL_POLL: Duration = Duration::from_millis(50);

#[async_trait]
impl ProjectHomeTurnPort for DaemonProjectHome {
    /// Refuse a session that cannot take a turn, then deliver `text` by the `turn_input` its agent's
    /// spec declares: no slot (naming the agent), a stopped session (naming `ResumeSession`) and a
    /// pending question or permission (naming the answer tool) are each refused with nothing typed.
    async fn send_session_message(
        &self,
        target: &SessionTarget,
        text: &str,
    ) -> Result<TurnDelivery, String> {
        let slot = self.turn_input_of(target)?;
        if !target.is_active {
            return Err(format!(
                "session {} is stopped: resume it with ResumeSession (optionally with this message)",
                target.session_id
            ));
        }
        self.refuse_while_waiting_on_an_answer(target)?;
        let submit_key = terminal_submit_key(&target.session_id, slot)?;
        let echo_seen = self
            .paste_and_submit(&target.session_id, text, &submit_key)
            .await?;
        Ok(TurnDelivery::TerminalPaste { echo_seen })
    }

    /// Resume `target` as the web's Resume does, then give `message`, if any, to the resumed agent as
    /// its first turn once its terminal has drawn. A running session is left alone.
    async fn resume_session(
        &self,
        target: &SessionTarget,
        message: Option<&str>,
    ) -> Result<ResumeOutcome, String> {
        if target.is_active {
            return Ok(ResumeOutcome::Running);
        }
        // Refused before anything is resumed: a message the agent cannot take must not leave the
        // session resumed with the message dropped.
        let submit_key = match message {
            Some(_) => Some(terminal_submit_key(
                &target.session_id,
                self.turn_input_of(target)?,
            )?),
            None => None,
        };
        self.launch
            .resume_session_at_session_coordinate(tddy_rpc::Request::direct(ResumeSessionRequest {
                session_token: self.session_token.clone(),
                session_id: target.session_id.clone(),
                legacy_connect: false,
            }))
            .await
            .map_err(|status| format!("cannot resume: {}", status.message()))?;
        let mut delivered = None;
        if let (Some(message), Some(submit_key)) = (message, submit_key) {
            until_the_terminal_has_drawn(&self.terminals, &target.session_id).await?;
            let echo_seen = self
                .paste_and_submit(&target.session_id, message, &submit_key)
                .await
                .map_err(|e| format!("resumed, but the message was not delivered: {e}"))?;
            delivered = Some(TurnDelivery::TerminalPaste { echo_seen });
        }
        Ok(ResumeOutcome::Resumed { message: delivered })
    }
}

/// The submit key of a `terminal_paste` slot, or the refusal of an `acp_prompt` one.
pub(in crate::exec_tool) fn terminal_submit_key(
    session_id: &str,
    slot: TurnInputSlot,
) -> Result<String, String> {
    match slot {
        TurnInputSlot::TerminalPaste { submit_key } => Ok(submit_key),
        // TODO(acp-turn-input): no ACP agent declares `acp_prompt` yet, so the daemon holds no
        // route to a session's ACP connection; the delivery is covered by the tool-engine unit
        // test with a fake port only (developer decision, 2026-11-12;
        // docs/dev/todo/2026-11-13-acp-turn-input-is-not-delivered.md).
        TurnInputSlot::AcpPrompt => Err(format!(
            "session {session_id}'s agent declares turn_input acp_prompt, which this host cannot deliver yet"
        )),
    }
}

impl DaemonProjectHome {
    /// The `turn_input` the target's agent declares, or a refusal naming the agent.
    pub(in crate::exec_tool) fn turn_input_of(
        &self,
        target: &SessionTarget,
    ) -> Result<TurnInputSlot, String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &target.session_id);
        let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &session_dir,
        )
        .map_err(|e| format!("cannot read session {}'s record: {e}", target.session_id))?;
        let session_type = metadata.session_type.as_deref().unwrap_or_default();
        let agent = self
            .launch
            .coding_agents
            .agents()
            .for_session_type(session_type)
            .ok_or_else(|| {
                format!(
                    "session {} is of type {session_type:?}, which no coding agent declares, so it takes no message (no turn_input)",
                    target.session_id
                )
            })?;
        agent.turn_input().cloned().ok_or_else(|| {
            format!(
                "agent {} declares no turn_input, so a session of it takes no message",
                agent.id
            )
        })
    }

    /// Refuse while the session's agent waits on a permission prompt or a question that can be
    /// answered, naming the tool that answers it. A record with no request id (one written before
    /// an idle wait stopped being recorded) has nothing to answer and does not refuse.
    fn refuse_while_waiting_on_an_answer(&self, target: &SessionTarget) -> Result<(), String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &target.session_id);
        let pending = tddy_changeset_format::pending_question::read_pending_question_on(
            self.fs.as_ref(),
            &session_dir,
        )
        .map_err(|e| {
            format!(
                "cannot read session {}'s pending question: {e}",
                target.session_id
            )
        })?;
        match pending.filter(|pending| !pending.request_id.is_empty()) {
            None => Ok(()),
            Some(pending) => {
                let answer_tool = if pending.kind == "permission" {
                    "AnswerSessionPermission"
                } else {
                    "AnswerSessionQuestion"
                };
                Err(format!(
                    "session {} is waiting on {} {:?}: answer it with {answer_tool} instead",
                    target.session_id, pending.kind, pending.request_id
                ))
            }
        }
    }

    /// Type `text` into the session's main terminal — as a bracketed paste when the terminal turned
    /// it on — then, once the agent has echoed it, `submit_key` as a write of its own
    /// ([`TerminalTyping`]). Answers whether the echo was seen. The control lease is neither read
    /// nor changed: the daemon is the writer, and the terminal's holder keeps it.
    pub(crate) async fn paste_and_submit(
        &self,
        session_id: &str,
        text: &str,
        submit_key: &str,
    ) -> Result<bool, String> {
        paste_and_submit_to(
            self.tools.typing.as_ref(),
            &self.terminals,
            session_id,
            text,
            submit_key,
        )
        .await
    }
}

/// Wait for a resumed session's main terminal to exist and show something: the agent has drawn.
pub(in crate::exec_tool) async fn until_the_terminal_has_drawn(
    terminals: &DaemonTerminalSessionStore,
    session_id: &str,
) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + RESUMED_TERMINAL_READY_TIMEOUT;
    loop {
        if let Some(terminal) = terminals.get_terminal(session_id, MAIN_TERMINAL_ID).await {
            let drawn = terminal
                .capture()
                .lock()
                .ok()
                .and_then(|capture| capture.text_grid())
                .is_some_and(|grid| grid.lines.iter().any(|line| !line.trim().is_empty()));
            if drawn {
                return Ok(());
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "resumed, but session {session_id}'s terminal showed nothing within {}s, so the message was not delivered",
                RESUMED_TERMINAL_READY_TIMEOUT.as_secs()
            ));
        }
        tokio::time::sleep(RESUMED_TERMINAL_POLL).await;
    }
}

/// [`DaemonProjectHome::paste_and_submit`] over a terminal store alone, for the watch waker
/// (`#activity-wake` 3/3), which holds the store and no project-home caller. Answers whether the
/// agent echoed the paste before the submit key was pressed.
pub(crate) async fn paste_and_submit_to(
    typing: &dyn TerminalTyping,
    terminals: &DaemonTerminalSessionStore,
    session_id: &str,
    text: &str,
    submit_key: &str,
) -> Result<bool, String> {
    let terminal = terminals
        .get_terminal(session_id, MAIN_TERMINAL_ID)
        .await
        .ok_or_else(|| format!("session {session_id} has no live terminal"))?;
    let bracketed_paste = terminal
        .capture()
        .lock()
        .map_err(|_| format!("session {session_id}'s terminal capture is poisoned"))?
        .text_grid()
        .ok_or_else(|| format!("session {session_id}'s terminal size is not known yet"))?
        .bracketed_paste;
    let echo_seen = typing
        .paste_and_submit(
            &LiveTerminal(terminal.as_ref()),
            text,
            submit_key,
            bracketed_paste,
        )
        .await?;
    Ok(echo_seen.unwrap_or(false))
}

/// A session's live terminal as [`TerminalTyping`] types into it: the output offset its capture has
/// reached, and its input.
struct LiveTerminal<'a>(&'a dyn TerminalSession);

#[async_trait]
impl TypingTerminal for LiveTerminal<'_> {
    async fn output_offset(&self) -> Result<u64, String> {
        self.0
            .capture()
            .lock()
            .map(|capture| capture.end_offset())
            .map_err(|_| "the terminal capture is poisoned".to_string())
    }

    async fn write(&self, bytes: Vec<u8>) -> Result<(), String> {
        self.0.send_input(bytes.into(), 0);
        Ok(())
    }
}
