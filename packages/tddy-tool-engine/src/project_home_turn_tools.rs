//! `SendSessionMessage` and `ResumeSession`: an orchestrator drives another session's turns the way
//! `/yolo-pr-stack` drives a subagent — it hands a running session a new turn, and resumes a stopped
//! one, optionally with a first message (`#orchestrators` 4/11).
//!
//! - **`SendSessionMessage`** gives a running session's agent one new turn, delivered the way the
//!   agent's YAML spec declares (`coding_agent.turn_input`): a terminal paste followed by the submit
//!   key for a terminal agent, the ACP prompt for an ACP agent. It takes **no terminal control
//!   lease**: a person holding control in the browser keeps it. A session whose agent declares no
//!   `turn_input` is refused naming the agent; a stopped one is refused naming `ResumeSession`; one
//!   waiting on a permission prompt or a question is refused naming the answer tools.
//! - **`ResumeSession`** does what the web's Resume does, then delivers `message`, if any, as the
//!   resumed agent's first turn once its terminal is ready. A session that is already running
//!   answers `running` and is left alone.
//!
//! Both are target tools: they take
//! [`TARGET_DAEMON_INSTANCE_ID`](crate::project_home_tools::TARGET_DAEMON_INSTANCE_ID) and the
//! daemon forwards a call naming another host to that host whole, so the port below is only ever
//! asked about this host's sessions.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.
//! Feature doc: docs/ft/daemon/project-concept.md § Sending a session a turn.

use serde::Deserialize;
use serde_json::{json, Value};
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::project_home_tools::resolve_target;
use crate::project_home_tools::{target_host_property, tool_def, TARGET_DAEMON_INSTANCE_ID};
use crate::ToolOutcome;
use tddy_tool_engine_contract::ToolDef;

pub(crate) use tddy_tool_engine_api::api::project_home_turn::ProjectHomeTurnPort;
pub(crate) use tddy_tool_engine_session_tools::tool_names::{RESUME_SESSION, SEND_SESSION_MESSAGE};

/// Whether `name` is [`SEND_SESSION_MESSAGE`] or [`RESUME_SESSION`].
pub fn is_project_home_turn_tool(name: &str) -> bool {
    matches!(name, SEND_SESSION_MESSAGE | RESUME_SESSION)
}

/// The tools' definitions.
pub fn project_home_turn_tool_defs() -> Vec<ToolDef> {
    vec![
        tool_def(
            SEND_SESSION_MESSAGE,
            "Give a running session of this project a new turn: text is delivered to its agent the way the agent's spec declares (pasted into its terminal and submitted, or sent as an ACP prompt), as if its operator had typed it. Takes no terminal control: a person watching the session keeps control, and you need not ClaimSessionTerminal. Answers session_id and delivered_via (terminal_paste or acp_prompt); a terminal paste also answers echo_seen — false means the agent showed no echo of the paste within 5 seconds and the submit key was pressed anyway. A stopped session is refused: resume it with ResumeSession. A session waiting on a permission prompt or a question is refused: answer it with AnswerSessionPermission or AnswerSessionQuestion. A session whose agent declares no way to take a turn is refused naming the agent. Read the result with ReadSessionActivity, ReadSessionTranscript or ReadSessionTerminal, or wait for its turn to end with WaitProjectNotifications.",
            json!({
                "type": "object",
                "properties": {
                    "session_id": {
                        "type": "string",
                        "description": "The session of this project to message, as ListProjectSessions reports it."
                    },
                    "text": {
                        "type": "string",
                        "minLength": 1,
                        "description": "The message, as the agent's operator would type it. It is submitted for you."
                    },
                    TARGET_DAEMON_INSTANCE_ID: target_host_property()
                },
                "required": ["session_id", "text"]
            }),
        ),
        tool_def(
            RESUME_SESSION,
            "Resume a stopped session of this project, as the web UI's Resume does, and optionally give it message as its first turn once its agent is ready. Answers session_id and outcome: resumed, or running when the session was already running, in which case nothing is done (use SendSessionMessage to give a running session a turn).",
            json!({
                "type": "object",
                "properties": {
                    "session_id": {
                        "type": "string",
                        "description": "The session of this project to resume, as ListProjectSessions reports it."
                    },
                    "message": {
                        "type": "string",
                        "description": "A first turn for the resumed agent. Omit to resume without one."
                    },
                    TARGET_DAEMON_INSTANCE_ID: target_host_property()
                },
                "required": ["session_id"]
            }),
        ),
    ]
}

/// Run [`SEND_SESSION_MESSAGE`] or [`RESUME_SESSION`] for `home`.
///
/// Bad arguments, a target refusal and a refusal of the port come back as an `is_error` outcome
/// naming what was refused; the role refusal is the daemon's and happens before this is called.
pub async fn execute_project_home_turn_tool(
    port: &dyn ProjectHomeTurnPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    if !is_project_home_turn_tool(tool_name) {
        return ToolOutcome::err(format!("unknown project-home turn tool: {tool_name}"));
    }
    let args: Value = match serde_json::from_str(args_json) {
        Ok(v) => v,
        Err(e) => return ToolOutcome::err(format!("invalid args_json: {e}")),
    };
    if tool_name == SEND_SESSION_MESSAGE {
        send_session_message(port, home, args).await
    } else {
        resume_session(port, home, args).await
    }
}

#[derive(Deserialize)]
struct SendArgs {
    session_id: String,
    text: String,
}

#[derive(Deserialize)]
struct ResumeArgs {
    session_id: String,
    #[serde(default)]
    message: Option<String>,
}

/// `SendSessionMessage`: refuse an empty text, resolve the target, deliver. Answers
/// `{session_id, delivered_via}`.
async fn send_session_message(
    port: &dyn ProjectHomeTurnPort,
    home: &HomeCaller,
    args: Value,
) -> ToolOutcome {
    let args: SendArgs = match serde_json::from_value(args) {
        Ok(a) => a,
        Err(e) => {
            return ToolOutcome::err(format!("{SEND_SESSION_MESSAGE}: invalid arguments: {e}"))
        }
    };
    if args.text.trim().is_empty() {
        return ToolOutcome::err(format!(
            "{SEND_SESSION_MESSAGE}: text is empty: nothing to send"
        ));
    }
    let target = match resolve_target(port, home, &args.session_id).await {
        Ok(t) => t,
        Err(outcome) => return outcome,
    };
    match port.send_session_message(&target, &args.text).await {
        Ok(delivery) => {
            let mut answer =
                json!({ "session_id": target.session_id, "delivered_via": delivery.as_str() });
            if let Some(echo_seen) = delivery.echo_seen() {
                answer["echo_seen"] = json!(echo_seen);
            }
            ToolOutcome::ok(answer.to_string())
        }
        Err(e) => ToolOutcome::err(format!("{SEND_SESSION_MESSAGE}: {e}")),
    }
}

/// `ResumeSession`: resolve the target, resume it, with the first message if one was given.
/// Answers `{session_id, outcome}`. An empty message is no message.
async fn resume_session(
    port: &dyn ProjectHomeTurnPort,
    home: &HomeCaller,
    args: Value,
) -> ToolOutcome {
    let args: ResumeArgs = match serde_json::from_value(args) {
        Ok(a) => a,
        Err(e) => return ToolOutcome::err(format!("{RESUME_SESSION}: invalid arguments: {e}")),
    };
    let target = match resolve_target(port, home, &args.session_id).await {
        Ok(t) => t,
        Err(outcome) => return outcome,
    };
    let message = args.message.as_deref().filter(|m| !m.trim().is_empty());
    match port.resume_session(&target, message).await {
        Ok(outcome) => {
            let mut answer =
                json!({ "session_id": target.session_id, "outcome": outcome.as_str() });
            if let Some(echo_seen) = outcome.echo_seen() {
                answer["echo_seen"] = json!(echo_seen);
            }
            ToolOutcome::ok(answer.to_string())
        }
        Err(e) => ToolOutcome::err(format!("{RESUME_SESSION}: {e}")),
    }
}
