//! `NotifyOperator`: a session with a standing role — the project-home main — notifies its operator
//! in its own words (`#home-inbox` 11/11).
//!
//! It is `tddy-tools notify` (`#home-inbox` 1/8) for an agent that has no shell to run the CLI in:
//! the same title, markdown body, level and sound, published as the same `AGENT` attention
//! notification, so Telegram and the desktop show it as they show the CLI's.
//!
//! Served to a session with a standing role only; a session without one notifies with the CLI. The
//! caller is the one the daemon's exec-tool path already authenticated and whose role it read from
//! the session's own record, so this tool takes no credential: the daemon publishes for the calling
//! session ([`ProjectHomeNotifyPort::notify_operator`]).
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;
use tddy_daemon_kernel_api::api::agent_notification_limits::validate_agent_notification;
use tddy_service_interface::proto::activity::NotificationLevel;
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::project_home_tools::tool_def;
use crate::ToolOutcome;
use tddy_tool_engine_contract::ToolDef;

pub const NOTIFY_OPERATOR: &str = "NotifyOperator";

/// Whether `name` is [`NOTIFY_OPERATOR`].
pub fn is_project_home_notify_tool(name: &str) -> bool {
    name == NOTIFY_OPERATOR
}

/// [`NOTIFY_OPERATOR`]'s definition.
pub fn notify_operator_tool_def() -> ToolDef {
    tool_def(
        NOTIFY_OPERATOR,
        "Notify your operator, who is often not watching: when long work finishes, or something \
         blocks you and needs them while they are likely away. Give a one-line title (at most 200 \
         characters) and a markdown body_markdown (at most 2,000; empty for a title-only notice); \
         level is info, success, warning or error (info when omitted), and sound alerts them \
         audibly. It reaches them as an agent notification on every surface they watch (Telegram, \
         the desktop). A title or body over its limit is refused, saying why. Never use it for \
         routine progress: every notification interrupts a person.",
        json!({
            "type": "object",
            "properties": {
                "title": {
                    "type": "string",
                    "description": "One line, 1 to 200 characters."
                },
                "body_markdown": {
                    "type": "string",
                    "description": "Markdown, at most 2,000 characters."
                },
                "level": {
                    "type": "string",
                    "enum": ["info", "success", "warning", "error"],
                    "description": "How the notice reads; info when omitted."
                },
                "sound": {
                    "type": "boolean",
                    "description": "Whether to alert the operator audibly; silent when omitted."
                }
            },
            "required": ["title", "body_markdown"]
        }),
    )
}

/// [`NOTIFY_OPERATOR`]'s arguments, as the agent writes them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct NotifyOperatorArgs {
    pub title: String,
    pub body_markdown: String,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub sound: Option<bool>,
}

impl NotifyOperatorArgs {
    /// The notice these arguments ask for, or why it is refused: a title empty after trimming or
    /// over 200 characters, or a body over 2,000 — the limits `tddy-tools notify` is held to
    /// ([`tddy_daemon_kernel_api::api::agent_notification_limits`]), refused and never truncated — or a level
    /// other than `info`, `success`, `warning` or `error`. An omitted level is `info`, an omitted
    /// sound silent.
    pub fn into_notice(self) -> Result<OperatorNotice, String> {
        validate_agent_notification(&self.title, &self.body_markdown)
            .map_err(|reason| format!("{NOTIFY_OPERATOR}: {reason}"))?;
        let level = match self.level.as_deref().map(str::trim) {
            None | Some("") | Some("info") => NotificationLevel::Info,
            Some("success") => NotificationLevel::Success,
            Some("warning") => NotificationLevel::Warning,
            Some("error") => NotificationLevel::Error,
            Some(other) => {
                return Err(format!(
                "{NOTIFY_OPERATOR}: unknown level {other:?}; use info, success, warning or error"
            ))
            }
        };
        Ok(OperatorNotice {
            title: self.title,
            body_markdown: self.body_markdown,
            level,
            sound: self.sound.unwrap_or(false),
        })
    }
}

/// One notice for the calling session's operator, as the daemon publishes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorNotice {
    pub title: String,
    pub body_markdown: String,
    pub level: NotificationLevel,
    pub sound: bool,
}

/// What the tool needs from the daemon: publishing a notice for the calling session.
#[async_trait]
pub trait ProjectHomeNotifyPort: Send + Sync {
    /// Publish `notice` for `home`'s session as one `AGENT` attention notification. An error names
    /// why it was not published: an over-long title or body, or a session the daemon cannot
    /// publish for.
    ///
    /// The default refuses, so a port that publishes nothing need not name it.
    async fn notify_operator(
        &self,
        home: &HomeCaller,
        notice: OperatorNotice,
    ) -> Result<(), String> {
        let _ = (home, notice);
        Err("this host publishes no operator notifications".to_string())
    }
}

/// Run [`NOTIFY_OPERATOR`] for `home`.
///
/// Bad arguments and the port's refusal come back as an `is_error` outcome naming what was refused;
/// the role refusal is the daemon's and happens before this is called.
pub async fn execute_project_home_notify_tool(
    port: &dyn ProjectHomeNotifyPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    let args: NotifyOperatorArgs = match serde_json::from_str(args_json) {
        Ok(args) => args,
        Err(e) => return ToolOutcome::err(format!("{tool_name}: invalid arguments: {e}")),
    };
    let notice = match args.into_notice() {
        Ok(notice) => notice,
        Err(refusal) => return ToolOutcome::err(refusal),
    };
    match port.notify_operator(home, notice).await {
        Ok(()) => ToolOutcome::ok(json!({ "published": true }).to_string()),
        Err(reason) => ToolOutcome::err(format!("{tool_name}: {reason}")),
    }
}
