//! Granular session activity status driven by per-session Claude Code hooks.
//!
//! The daemon writes each claude-cli session a hooks file of its own in its worktree
//! (`.tddy/hooks/<session_id>/claude-settings.json`, loaded with `--settings`) wiring its
//! hook events to `tddy-tools session-hook`. That command reads the hook event JSON from stdin,
//! calls [`activity_status_from_hook`] to get a status, and POSTs it to the daemon via
//! [`ReportSessionStatus`] gRPC. This module owns the pure, side-effect-free mapping and parse
//! functions — shared between the reporter (tddy-tools) and the receiver (tddy-daemon).

use serde::Deserialize;

// ---------------------------------------------------------------------------
// Status enum
// ---------------------------------------------------------------------------

/// Granular activity status for a claude-cli session, derived from Claude Code hook events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionActivityStatus {
    /// `SessionStart` — session has just been started or resumed.
    Started,
    /// `UserPromptSubmit` — user sent a prompt; Claude is processing.
    Running,
    /// `PostToolUse` — a tool call completed; still in the agentic loop.
    ExecutingTool,
    /// `Notification` (permission_prompt / elicitation_dialog / idle_prompt / question_prompt)
    /// — waiting on the user to approve a tool, answer a question, or re-engage.
    WaitingForInput,
    /// `Stop` — Claude finished responding for this turn.
    Done,
    /// `SessionEnd` — session terminated.
    Ended,
    /// `StopFailure` whose error is a usage limit (`#queue-truth` 8/12) — the turn ended because the
    /// account hit its limit, not because the agent finished. Reported by `tddy-tools session-hook`
    /// only once [`crate::usage_limit::classify_stop`] says so.
    UsageLimited,
}

impl SessionActivityStatus {
    /// Canonical wire string used in the gRPC request and `.session.yaml`.
    ///
    /// These strings are stable — changing them is a breaking change for persisted YAML and any
    /// dashboard that reads `activity_status`.
    pub fn as_wire(self) -> &'static str {
        match self {
            SessionActivityStatus::Started => "Started",
            SessionActivityStatus::Running => "Running",
            SessionActivityStatus::ExecutingTool => "ExecutingTool",
            SessionActivityStatus::WaitingForInput => "WaitingForInput",
            SessionActivityStatus::Done => "Done",
            SessionActivityStatus::Ended => "Ended",
            SessionActivityStatus::UsageLimited => "UsageLimited",
        }
    }

    /// Parse a wire string back into a `SessionActivityStatus`.
    ///
    /// Returns `None` for unknown strings — callers should reject the request with
    /// `InvalidArgument`.
    pub fn from_wire(s: &str) -> Option<Self> {
        match s {
            "Started" => Some(SessionActivityStatus::Started),
            "Running" => Some(SessionActivityStatus::Running),
            "ExecutingTool" => Some(SessionActivityStatus::ExecutingTool),
            "WaitingForInput" => Some(SessionActivityStatus::WaitingForInput),
            "Done" => Some(SessionActivityStatus::Done),
            "Ended" => Some(SessionActivityStatus::Ended),
            "UsageLimited" => Some(SessionActivityStatus::UsageLimited),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Hook event → status mapping
// ---------------------------------------------------------------------------

/// Map a Claude Code hook event to a granular [`SessionActivityStatus`].
///
/// Returns `None` for events that are not relevant to session activity (no-op: the caller should
/// exit 0 without contacting the daemon).
///
/// `hook_event_name` is the `hook_event_name` field from the Claude Code hook stdin JSON.
/// `notification_type` is the `notification_type` field, present only for `Notification` events.
pub fn activity_status_from_hook(
    hook_event_name: &str,
    notification_type: Option<&str>,
) -> Option<SessionActivityStatus> {
    activity_status_from_hook_with_tool(hook_event_name, notification_type, None)
}

/// The tool whose input is a set of questions for the operator, rather than an action.
pub const ASK_USER_QUESTION_TOOL: &str = "AskUserQuestion";

/// Muse Code's counterpart of [`ASK_USER_QUESTION_TOOL`]: its input is Claude's shape plus a
/// per-question `id`, without `multiSelect`.
pub const REQUEST_USER_INPUT_TOOL: &str = "request_user_input";

/// Whether a hook event asks the operator something: a `PermissionRequest`, or a `PreToolUse` of
/// [`ASK_USER_QUESTION_TOOL`] or [`REQUEST_USER_INPUT_TOOL`] (`#home-inbox` 3/8). Each is a hook
/// its agent waits on.
pub fn hook_event_asks_a_question(hook_event_name: &str, tool_name: Option<&str>) -> bool {
    match hook_event_name {
        "PermissionRequest" => true,
        "PreToolUse" => {
            tool_name == Some(ASK_USER_QUESTION_TOOL) || tool_name == Some(REQUEST_USER_INPUT_TOOL)
        }
        _ => false,
    }
}

/// [`activity_status_from_hook`] for an event that may name a tool: `PermissionRequest`, and
/// `PreToolUse` of `AskUserQuestion` or `request_user_input`, map to `WaitingForInput`
/// (`#home-inbox` 3/8). Every other `PreToolUse` maps to `None`, as it always has.
///
/// `tool_name` is the `tool_name` field of the hook stdin JSON, present on tool events.
pub fn activity_status_from_hook_with_tool(
    hook_event_name: &str,
    notification_type: Option<&str>,
    tool_name: Option<&str>,
) -> Option<SessionActivityStatus> {
    if hook_event_asks_a_question(hook_event_name, tool_name) {
        return Some(SessionActivityStatus::WaitingForInput);
    }
    match hook_event_name {
        // Claude Code CLI (PascalCase)
        "SessionStart" | "sessionStart" => Some(SessionActivityStatus::Started),
        "UserPromptSubmit" | "beforeSubmitPrompt" => Some(SessionActivityStatus::Running),
        "PostToolUse" | "postToolUse" => Some(SessionActivityStatus::ExecutingTool),
        "Notification" => match notification_type {
            Some("permission_prompt")
            | Some("elicitation_dialog")
            | Some("idle_prompt")
            | Some("question_prompt") => Some(SessionActivityStatus::WaitingForInput),
            _ => None,
        },
        "Stop" | "stop" => Some(SessionActivityStatus::Done),
        "SessionEnd" | "sessionEnd" => Some(SessionActivityStatus::Ended),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Hook event JSON parsing
// ---------------------------------------------------------------------------

/// Parsed subset of the Claude Code hook stdin JSON payload.
///
/// Unknown fields (e.g. `transcript_path`) are ignored by serde — safe because Claude Code may add
/// fields per event type.
///
/// Not `Eq`: `tool_input` is a `serde_json::Value`, which is not (`#home-inbox` 3/8).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HookEvent {
    #[serde(alias = "hookEventName")]
    pub hook_event_name: String,
    #[serde(default, alias = "conversationId")]
    pub session_id: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    /// Present only for `Notification` events. Distinguishes permission_prompt /
    /// elicitation_dialog / idle_prompt / etc.
    #[serde(default, alias = "notificationType")]
    pub notification_type: Option<String>,
    /// The agent's own words, when the event carries them — on a `Notification`, what it is
    /// waiting on.
    #[serde(default)]
    pub message: Option<String>,
    /// The tool a `PreToolUse`, `PostToolUse` or `PermissionRequest` event is about.
    #[serde(default, alias = "toolName")]
    pub tool_name: Option<String>,
    /// That tool's input, as the hook sent it.
    #[serde(default, alias = "toolInput")]
    pub tool_input: Option<serde_json::Value>,
    /// Why a `SessionStart` fired — `startup`, `resume`, `clear` or `compact`. `clear` is a fresh
    /// conversation inside the running session, which claude.yaml declares as its conversation
    /// rotation (`#orchestrators` 6/11).
    #[serde(default)]
    pub source: Option<String>,
}

impl HookEvent {
    /// Convenience: derive the activity status for this event.
    pub fn activity_status(&self) -> Option<SessionActivityStatus> {
        activity_status_from_hook_with_tool(
            &self.hook_event_name,
            self.notification_type.as_deref(),
            self.tool_name.as_deref(),
        )
    }
}

/// The top-level string fields of the hook event JSON in `stdin_json`, by name — what
/// `ReportSessionStatusRequest.hook_fields` carries, so the daemon can match an agent spec's
/// `conversation.rotation` (`when`, `id_field`) without the hook knowing any spec
/// (`#orchestrators` 6/11). Fields that are not strings (a tool's input, a number) are left out,
/// and JSON that is not an object yields none.
#[must_use]
pub fn hook_event_fields(stdin_json: &str) -> std::collections::HashMap<String, String> {
    match serde_json::from_str::<serde_json::Value>(stdin_json) {
        Ok(serde_json::Value::Object(fields)) => fields
            .into_iter()
            .filter_map(|(name, value)| match value {
                serde_json::Value::String(text) => Some((name, text)),
                _ => None,
            })
            .collect(),
        _ => std::collections::HashMap::new(),
    }
}

/// Parse the Claude Code hook event JSON delivered on stdin.
pub fn parse_hook_event(stdin_json: &str) -> Result<HookEvent, serde_json::Error> {
    serde_json::from_str(stdin_json)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    // --- Status mapping (one test per table row, happy paths first) ----------

    /// `SessionStart` maps to `Started`.
    #[test]
    fn session_start_event_maps_to_started() {
        // When
        let status = activity_status_from_hook("SessionStart", None);

        // Then
        assert_eq!(status, Some(SessionActivityStatus::Started));
    }

    /// `UserPromptSubmit` maps to `Running`.
    #[test]
    fn user_prompt_submit_maps_to_running() {
        // When
        let status = activity_status_from_hook("UserPromptSubmit", None);

        // Then
        assert_eq!(status, Some(SessionActivityStatus::Running));
    }

    /// `PostToolUse` maps to `ExecutingTool`.
    #[test]
    fn post_tool_use_maps_to_executing_tool() {
        // When
        let status = activity_status_from_hook("PostToolUse", None);

        // Then
        assert_eq!(status, Some(SessionActivityStatus::ExecutingTool));
    }

    /// `Notification` with `notification_type = permission_prompt` → `WaitingForInput`.
    #[test]
    fn notification_permission_prompt_maps_to_waiting_for_input() {
        // When
        let status = activity_status_from_hook("Notification", Some("permission_prompt"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `Notification` with `notification_type = elicitation_dialog` → `WaitingForInput`.
    #[test]
    fn notification_elicitation_dialog_maps_to_waiting_for_input() {
        // When
        let status = activity_status_from_hook("Notification", Some("elicitation_dialog"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `Notification` with `notification_type = idle_prompt` → `WaitingForInput`.
    #[test]
    fn notification_idle_prompt_maps_to_waiting_for_input() {
        // When
        let status = activity_status_from_hook("Notification", Some("idle_prompt"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `Notification` with `notification_type = question_prompt` (Muse Code waiting in its
    /// `request_user_input` selection UI) → `WaitingForInput`.
    #[test]
    fn notification_question_prompt_maps_to_waiting_for_input() {
        // When
        let status = activity_status_from_hook("Notification", Some("question_prompt"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `Stop` maps to `Done`.
    #[test]
    fn stop_event_maps_to_done() {
        // When
        let status = activity_status_from_hook("Stop", None);

        // Then
        assert_eq!(status, Some(SessionActivityStatus::Done));
    }

    /// `SessionEnd` maps to `Ended`.
    #[test]
    fn session_end_maps_to_ended() {
        // When
        let status = activity_status_from_hook("SessionEnd", None);

        // Then
        assert_eq!(status, Some(SessionActivityStatus::Ended));
    }

    /// Cursor `sessionStart` maps to `Started`.
    #[test]
    fn cursor_session_start_maps_to_started() {
        assert_eq!(
            activity_status_from_hook("sessionStart", None),
            Some(SessionActivityStatus::Started)
        );
    }

    /// Cursor `beforeSubmitPrompt` maps to `Running`.
    #[test]
    fn cursor_before_submit_prompt_maps_to_running() {
        assert_eq!(
            activity_status_from_hook("beforeSubmitPrompt", None),
            Some(SessionActivityStatus::Running)
        );
    }

    /// Cursor `postToolUse` maps to `ExecutingTool`.
    #[test]
    fn cursor_post_tool_use_maps_to_executing_tool() {
        assert_eq!(
            activity_status_from_hook("postToolUse", None),
            Some(SessionActivityStatus::ExecutingTool)
        );
    }

    /// Cursor `stop` maps to `Done`.
    #[test]
    fn cursor_stop_maps_to_done() {
        assert_eq!(
            activity_status_from_hook("stop", None),
            Some(SessionActivityStatus::Done)
        );
    }

    /// Cursor `sessionEnd` maps to `Ended`.
    #[test]
    fn cursor_session_end_maps_to_ended() {
        assert_eq!(
            activity_status_from_hook("sessionEnd", None),
            Some(SessionActivityStatus::Ended)
        );
    }

    /// Cursor's `preToolUse` is a no-op for status, as Claude's `PreToolUse` is: the
    /// tool call it opens is reported as agent activity, not as a status.
    #[test]
    fn cursor_pre_tool_use_is_noop_for_status() {
        // When
        let status = activity_status_from_hook("preToolUse", None);

        // Then
        assert_eq!(status, None);
    }

    /// Cursor's `postToolUseFailure` is a no-op for status: the failed call is reported
    /// as agent activity, and the turn's end still comes from `stop`.
    #[test]
    fn cursor_post_tool_use_failure_is_noop_for_status() {
        // When
        let status = activity_status_from_hook("postToolUseFailure", None);

        // Then
        assert_eq!(status, None);
    }

    /// Unknown events (e.g. `PreToolUse`) return `None` — no-op, no daemon call.
    #[test]
    fn unknown_event_is_noop() {
        // When
        let status = activity_status_from_hook("PreToolUse", None);

        // Then
        assert_eq!(
            status, None,
            "unrecognised hook event should produce no status"
        );
    }

    /// `Notification` with an unknown subtype (e.g. `banner`) returns `None` — no-op.
    #[test]
    fn notification_unknown_subtype_is_noop() {
        // When
        let status = activity_status_from_hook("Notification", Some("banner"));

        // Then
        assert_eq!(
            status, None,
            "unknown notification subtype should produce no status"
        );
    }

    /// `as_wire()` returns the stable strings that the daemon and web UI depend on.
    #[rstest]
    #[case::started(SessionActivityStatus::Started, "Started")]
    #[case::running(SessionActivityStatus::Running, "Running")]
    #[case::executing_tool(SessionActivityStatus::ExecutingTool, "ExecutingTool")]
    #[case::waiting_for_input(SessionActivityStatus::WaitingForInput, "WaitingForInput")]
    #[case::done(SessionActivityStatus::Done, "Done")]
    #[case::ended(SessionActivityStatus::Ended, "Ended")]
    #[case::usage_limited(SessionActivityStatus::UsageLimited, "UsageLimited")]
    fn wire_strings_are_stable(#[case] status: SessionActivityStatus, #[case] expected: &str) {
        // When / Then
        assert_eq!(status.as_wire(), expected);
    }

    // --- stdin JSON parsing --------------------------------------------------

    /// Parse a `SessionStart` hook event with full fields; unknown fields are ignored.
    #[test]
    fn parses_session_start_event() {
        // Given
        let json = r#"{"hook_event_name":"SessionStart","session_id":"abc123","cwd":"/repo","transcript_path":"/tmp/t.jsonl"}"#;

        // When
        let ev = parse_hook_event(json).expect("must parse SessionStart event");

        // Then
        assert_eq!(ev.hook_event_name, "SessionStart");
        assert_eq!(ev.session_id.as_deref(), Some("abc123"));
        assert_eq!(ev.cwd.as_deref(), Some("/repo"));
        assert_eq!(ev.notification_type, None);
    }

    /// Parse a `Notification` event; `notification_type` must be captured.
    #[test]
    fn parses_notification_event_with_type() {
        // Given
        let json = r#"{"hook_event_name":"Notification","notification_type":"permission_prompt","session_id":"x","cwd":"/r","message":"run: Bash"}"#;

        // When
        let ev = parse_hook_event(json).expect("must parse Notification event");

        // Then
        assert_eq!(ev.hook_event_name, "Notification");
        assert_eq!(ev.notification_type.as_deref(), Some("permission_prompt"));
    }

    /// End-to-end: parse a notification event then derive activity status via the convenience
    /// method — proves `HookEvent::activity_status()` wires parse → map correctly.
    #[test]
    fn parsed_notification_event_maps_to_waiting_for_input() {
        // Given
        let json = r#"{"hook_event_name":"Notification","notification_type":"permission_prompt","session_id":"s1","cwd":"/w"}"#;

        // When
        let ev = parse_hook_event(json).unwrap();

        // Then
        assert_eq!(
            ev.activity_status(),
            Some(SessionActivityStatus::WaitingForInput)
        );
    }

    // --- Hooks that carry a question (`#home-inbox` 3/8) ----------------------

    /// `PermissionRequest` → `WaitingForInput`, whatever tool it is for.
    #[test]
    fn permission_request_maps_to_waiting_for_input() {
        // When
        let status = activity_status_from_hook_with_tool("PermissionRequest", None, Some("Bash"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// The tool-less mapping answers `PermissionRequest` the same way: it needs no tool name.
    #[test]
    fn permission_request_maps_to_waiting_for_input_without_a_tool_name() {
        // When
        let status = activity_status_from_hook("PermissionRequest", None);

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `PreToolUse` of `AskUserQuestion` → `WaitingForInput`.
    #[test]
    fn pre_tool_use_of_ask_user_question_maps_to_waiting_for_input() {
        // When
        let status =
            activity_status_from_hook_with_tool("PreToolUse", None, Some("AskUserQuestion"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `PreToolUse` of Muse's `request_user_input` → `WaitingForInput`, as for
    /// `AskUserQuestion`.
    #[test]
    fn pre_tool_use_of_request_user_input_maps_to_waiting_for_input() {
        // When
        let status =
            activity_status_from_hook_with_tool("PreToolUse", None, Some("request_user_input"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::WaitingForInput));
    }

    /// `PreToolUse` of any other tool stays a no-op, as it always has.
    #[rstest]
    #[case::bash(Some("Bash"))]
    #[case::no_tool_name(None)]
    fn pre_tool_use_of_any_other_tool_is_noop(#[case] tool_name: Option<&str>) {
        // When
        let status = activity_status_from_hook_with_tool("PreToolUse", None, tool_name);

        // Then
        assert_eq!(status, None);
    }

    /// A tool name changes nothing for the events that already mapped.
    #[test]
    fn a_tool_name_does_not_change_the_post_tool_use_mapping() {
        // When
        let status = activity_status_from_hook_with_tool("PostToolUse", None, Some("Bash"));

        // Then
        assert_eq!(status, Some(SessionActivityStatus::ExecutingTool));
    }

    /// The hook's `tool_name` and `tool_input` are kept, and `HookEvent::activity_status` uses the
    /// name: parse → map for an `AskUserQuestion` call.
    #[test]
    fn a_parsed_ask_user_question_event_maps_to_waiting_for_input() {
        // Given
        let json = r#"{"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[]}}"#;

        // When
        let ev = parse_hook_event(json).expect("must parse a PreToolUse event");

        // Then
        assert_eq!(ev.tool_name.as_deref(), Some("AskUserQuestion"));
        assert_eq!(ev.tool_input, Some(serde_json::json!({ "questions": [] })));
        assert_eq!(
            ev.activity_status(),
            Some(SessionActivityStatus::WaitingForInput)
        );
    }

    /// A parsed `PreToolUse` of another tool maps to nothing.
    #[test]
    fn a_parsed_bash_pre_tool_use_event_maps_to_no_status() {
        // Given
        let json =
            r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"ls"}}"#;

        // When
        let ev = parse_hook_event(json).expect("must parse a PreToolUse event");

        // Then
        assert_eq!(ev.activity_status(), None);
    }

    /// `parse_hook_event` rejects JSON that is missing the required `hook_event_name` field.
    #[test]
    fn parse_rejects_missing_hook_event_name() {
        // Given
        let json = r#"{"session_id":"s","cwd":"/r"}"#;

        // When
        let result = parse_hook_event(json);

        // Then
        assert!(
            result.is_err(),
            "missing hook_event_name must be a parse error"
        );
    }

    #[test]
    fn parses_antigravity_camel_case_hook_event() {
        // Given
        let json = r#"{"hookEventName":"SessionStart","conversationId":"conv-42","transcriptPath":"/tmp/t.jsonl"}"#;

        // When
        let ev = parse_hook_event(json).expect("must parse camelCase SessionStart event");

        // Then
        assert_eq!(ev.hook_event_name, "SessionStart");
        assert_eq!(ev.session_id.as_deref(), Some("conv-42"));
    }
}
