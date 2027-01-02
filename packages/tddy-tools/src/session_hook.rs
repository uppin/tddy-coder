//! `session-hook` subcommand: report granular session activity to the daemon.
//!
//! Claude Code invokes this binary as a hook (stdin = hook event JSON). The subcommand issues up
//! to two independent, fail-quiet daemon reports:
//! 1. **`ReportSessionStatus`** — maps the event to a [`SessionActivityStatus`] via
//!    [`activity_status_from_hook_with_tool`]; skipped when the mapping is `None` (no-op event).
//!    A permission or a question also carries its tool and that tool's input (`#home-inbox` 3/8).
//! 2. **`ReportAgentActivity`** — for `PreToolUse` / `PostToolUse` events (Cursor's
//!    `preToolUse` / `postToolUse` / `postToolUseFailure` normalize to the same pair), carries
//!    the tool payload (name, input, response, the agent's id for the call) so hook-driven
//!    sessions populate `agent-activity.jsonl`; skipped for every other event.
//!
//! Both go to `--daemon` over HTTP, or — when the hook was given `--daemon-socket` — over the
//! agent-tool socket of a daemon embedded in an application, which serves no HTTP RPC at all.
//!
//! **Fail-quiet contract**: any error (parse, network, daemon rejection) is printed to stderr and
//! swallowed — the process always exits 0. Claude Code must never be blocked by a failing hook,
//! and a failure in one report must not prevent the other.
//!
//! **One refusal**: a Claude `PreToolUse` of a Bash command that kills processes by pattern
//! (`pkill -f`, or an option after a `pkill` / `pgrep` pattern) is denied before anything is
//! reported — see [`process_kill_guard`]. Every agent on a host shares one OS user, so such a kill
//! reaches other sessions.

use clap::Args;
use prost::Message as _;
use std::io::Read;
use tddy_service_interface::proto::activity::{
    ReportAgentActivityRequest, ReportSessionStatusRequest, ReportSessionStatusResponse,
};
use tddy_session_activity_rules::hook_status::{parse_hook_event, ASK_USER_QUESTION_TOOL};

mod await_answer;
pub mod process_kill_guard;

use await_answer::{await_answer, await_question_decision};

/// An orchestrator's answer to one question of an `AskUserQuestion` call, as the daemon hands it to
/// the awaiting hook (`#home-inbox` 8/9).
pub use tddy_service_interface::proto::activity::QuestionAnswer;

/// The coordinate both reports are served at, read from `tddy-service` so this hook and the daemon
/// serving it cannot disagree about the name.
///
/// `#unbundle` node 7 moved `ReportSessionStatus` and `ReportAgentActivity` off
/// `the pre-unbundle monolithic RPC coordinate`, which no longer declares either. A name spelled out here would
/// go on posting to the vacated coordinate, and the fail-quiet contract above would swallow every
/// refusal: session status, the attention alerts read off it and every agent-activity row would
/// stop with nothing said. Hence the constant rather than a literal — the same reason
/// `tddy-session-sync`'s delta subscriber reads it.
const ACTIVITY_SERVICE: &str = tddy_service_interface::session_activity::ACTIVITY_SERVICE;

/// Output protocol for `tddy-tools session-hook`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum HookProtocol {
    #[default]
    Claude,
    Antigravity,
}

#[derive(Args)]
pub struct SessionHookArgs {
    /// Daemon session id (baked in at worktree-prep time).
    #[arg(long)]
    pub session: String,

    /// Daemon HTTP base URL (e.g. http://127.0.0.1:8899).
    #[arg(long, default_value = "http://127.0.0.1:8899")]
    pub daemon: String,

    /// The daemon's agent-facing Unix socket. Set for a daemon embedded in an application (Tddy
    /// Desktop), which serves no HTTP RPC; when given, both reports go over it instead of
    /// `--daemon`.
    #[arg(long)]
    pub daemon_socket: Option<std::path::PathBuf>,

    /// OS user owning the session directory.
    #[arg(long)]
    pub os_user: String,

    /// Per-session hook authentication token.
    #[arg(long)]
    pub hook_token: String,

    /// Claude Code hook event name (e.g. SessionStart, Stop). Optional for Cursor hooks that
    /// rely on stdin `hook_event_name` only.
    #[arg(long, default_value = "")]
    pub event: String,

    /// On a `PermissionRequest`, or a `PreToolUse` of `AskUserQuestion`, wait for the session's
    /// orchestrator to answer after reporting (`AwaitQuestionAnswer`), and print Claude's decision
    /// JSON when it does. The daemon decides whether there is anyone to wait for; with nobody, or no
    /// answer in time, nothing is printed and Claude shows its own prompt (`#home-inbox` 6/8, 8/9).
    #[arg(long)]
    pub await_answer: bool,

    /// How long the hook itself waits on `AwaitQuestionAnswer`, in seconds: past the daemon's own
    /// deadline (`claude_cli.answer_wait_secs`) and inside Claude's `timeout` for the hook, so the
    /// daemon answers `TIMED_OUT` first and Claude never kills a hook that is still waiting.
    #[arg(long, default_value_t = DEFAULT_AWAIT_TIMEOUT_SECS)]
    pub await_timeout_secs: u64,

    /// Hook payload / stdout response protocol (`claude` or `antigravity`).
    #[arg(long, value_enum, default_value_t = HookProtocol::Claude)]
    pub protocol: HookProtocol,

    /// Enforce read-only orchestrator tool policy on Antigravity `PreToolUse` hooks.
    #[arg(long)]
    pub orchestrator_guard: bool,

    /// MCP schema cache root allowed for `read_file` when `--orchestrator-guard` is enabled.
    #[arg(long)]
    pub mcp_cache_dir: Option<std::path::PathBuf>,
}

/// [`SessionHookArgs::await_timeout_secs`] when the hook command names none: the default
/// `answer_wait_secs` (120) plus five.
pub const DEFAULT_AWAIT_TIMEOUT_SECS: u64 = 125;

/// Claude Code's `PermissionRequest` decision for an orchestrator's answer — what this hook prints.
/// It lives in `tddy-session-activity`'s interface, which a target session's hook-log follower shares.
pub use tddy_session_activity_api::api::hook_decision::permission_decision_json;

/// The `ReportSessionStatus` request the hook event in `stdin_json` becomes, or `None` for an
/// event that maps to no status. The mapping itself lives in
/// [`tddy_session_activity_api::api::hook_request`], beside the daemon handling it serves, so a target
/// session's hook-log follower delivers with the same one.
///
/// A `PreToolUse` that does not wait for an answer is the catch-all reporting hook: it maps to no
/// status, only to the agent-activity report (a question is recorded by the hook that waits).
pub fn session_status_request(
    args: &SessionHookArgs,
    stdin_json: &str,
) -> Option<ReportSessionStatusRequest> {
    let hook_event_name = parse_hook_event(stdin_json)
        .ok()
        .map(|ev| ev.hook_event_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| args.event.clone());
    if hook_event_name == "PreToolUse" && !args.await_answer {
        return None;
    }
    tddy_session_activity_api::api::hook_request::session_status_request(
        &args.session,
        &args.hook_token,
        &args.os_user,
        &args.event,
        stdin_json,
    )
}

/// Protojson stdout response for `--protocol antigravity`: `PreToolUse` emits
/// `{"decision":"allow"}` and every other hook emits `{}`.
#[must_use]
pub fn antigravity_hook_response_json(hook_event_name: &str) -> &'static str {
    if hook_event_name == "PreToolUse" {
        r#"{"decision":"allow"}"#
    } else {
        "{}"
    }
}

/// Guarded Antigravity `PreToolUse` response: the orchestrator guard's decision as protojson.
#[must_use]
pub fn antigravity_guard_response_json(
    stdin_json: &str,
    mcp_cache_dir: Option<&std::path::Path>,
) -> String {
    let cache = mcp_cache_dir.map(std::path::Path::to_path_buf).or_else(|| {
        std::env::var_os("HOME").map(|home| {
            std::path::PathBuf::from(home).join(".gemini/antigravity-cli/mcp/tddy-tools")
        })
    });
    match tddy_session_activity_rules::antigravity_guard::evaluate_antigravity_orchestrator_guard(
        stdin_json,
        cache.as_deref(),
    ) {
        tddy_session_activity_rules::antigravity_guard::AntigravityGuardDecision::Allow => {
            r#"{"decision":"allow"}"#.to_string()
        }
        tddy_session_activity_rules::antigravity_guard::AntigravityGuardDecision::Deny {
            reason,
        } => serde_json::json!({"decision": "deny", "reason": reason}).to_string(),
    }
}

pub async fn run_session_hook(args: SessionHookArgs) {
    let protocol = args.protocol;
    let fallback_event = args.event.clone();
    let mut antigravity_written = false;
    if let Err(e) = try_run_session_hook(args, &mut antigravity_written).await {
        eprintln!("[session-hook] error (ignored, fail-quiet): {e}");
        if matches!(protocol, HookProtocol::Antigravity) && !antigravity_written {
            println!("{}", antigravity_hook_response_json(&fallback_event));
        }
    }
    // Always exit 0 — never block Claude Code.
}

/// Claude's `PreToolUse` decision denying the call in `stdin_json`, when it is a Bash command
/// [`process_kill_guard`] refuses; `None` for every other hook, tool and agent protocol.
///
/// Only the catch-all `PreToolUse` hook decides: the one that waits for an orchestrator's answer
/// (`--await-answer`, matched to `AskUserQuestion`) never sees a Bash call, and one decision per
/// call is what Claude reads.
#[must_use]
pub fn pre_tool_use_guard_decision(
    args: &SessionHookArgs,
    hook_event_name: &str,
    stdin_json: &str,
) -> Option<String> {
    if !matches!(args.protocol, HookProtocol::Claude)
        || hook_event_name != "PreToolUse"
        || args.await_answer
    {
        return None;
    }
    process_kill_guard::claude_denial(stdin_json)
}

async fn try_run_session_hook(
    args: SessionHookArgs,
    antigravity_written: &mut bool,
) -> anyhow::Result<()> {
    // Read stdin (hook event JSON). Done in a blocking task to avoid blocking the executor.
    let stdin_buf = tokio::task::spawn_blocking(|| {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map(|_| buf)
            .map_err(|e| anyhow::anyhow!("read stdin: {e}"))
    })
    .await
    .map_err(|e| anyhow::anyhow!("join error: {e}"))??;

    // Parse the hook event from stdin. Primary mapping uses `hook_event_name`; `--event` is a
    // backward-compat fallback for Claude hooks that still bake the flag into the command.
    let parsed = parse_hook_event(&stdin_buf).ok();
    let hook_event_name = parsed
        .as_ref()
        .map(|ev| ev.hook_event_name.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(args.event.as_str());

    // Decided before any report, so a daemon that is down or slow never lets the call through.
    if let Some(denial) = pre_tool_use_guard_decision(&args, hook_event_name, &stdin_buf) {
        // Claude reads the decision from stdout; nothing else this hook writes goes there.
        println!("{denial}");
    }

    // Agent-activity report (PreToolUse / PostToolUse only). Independent of the status report: a
    // failure here is logged and swallowed so it never blocks the status report or Claude Code.
    if let Err(e) = report_agent_activity(&args, hook_event_name, &stdin_buf).await {
        eprintln!("[session-hook] agent-activity report failed (ignored, fail-quiet): {e}");
    }

    let status_result = report_session_status(&args, &stdin_buf).await;
    if matches!(args.protocol, HookProtocol::Antigravity) {
        if args.orchestrator_guard && hook_event_name == "PreToolUse" {
            println!(
                "{}",
                antigravity_guard_response_json(&stdin_buf, args.mcp_cache_dir.as_deref())
            );
        } else {
            println!("{}", antigravity_hook_response_json(hook_event_name));
        }
        *antigravity_written = true;
    }
    let reported = status_result?;
    if args.await_answer {
        let request_id = reported
            .map(|response| response.request_id)
            .unwrap_or_default();
        let tool_name = parsed.as_ref().and_then(|ev| ev.tool_name.as_deref());
        if !request_id.is_empty() {
            // A question is answered in the shape of the hook holding it — `PreToolUse` first,
            // then `PermissionRequest` once that hold has ended — never as a permission.
            let decision = match (hook_event_name, tool_name) {
                (event @ ("PreToolUse" | "PermissionRequest"), Some(ASK_USER_QUESTION_TOOL)) => {
                    await_question_decision(&args, &stdin_buf, request_id, event).await?
                }
                ("PermissionRequest", _) => await_decision(&args, &stdin_buf, request_id).await?,
                _ => None,
            };
            if let Some(decision) = decision {
                // The decision is the only stdout this hook ever writes: Claude reads it.
                println!("{decision}");
            }
        }
    }
    Ok(())
}

/// Ask the daemon for the orchestrator's answer to the permission `request_id`, waiting at most
/// `--await-timeout-secs`, and map it to Claude's decision JSON.
async fn await_decision(
    args: &SessionHookArgs,
    stdin_json: &str,
    request_id: String,
) -> anyhow::Result<Option<String>> {
    let suggestions = serde_json::from_str::<serde_json::Value>(stdin_json)
        .ok()
        .and_then(|event| event.get("permission_suggestions").cloned());
    let answer = await_answer(
        args,
        request_id,
        suggestions
            .as_ref()
            .map(serde_json::Value::to_string)
            .unwrap_or_default(),
    )
    .await?;
    Ok(permission_decision_json(&answer, suggestions.as_ref()))
}

/// Send a `ReportSessionStatus` RPC for the status the hook event in `stdin_json` maps to.
///
/// Returns `Ok(None)` without contacting the daemon when the event maps to no status (no-op event),
/// and the daemon's response otherwise: its `request_id` names the question the report recorded.
async fn report_session_status(
    args: &SessionHookArgs,
    stdin_json: &str,
) -> anyhow::Result<Option<ReportSessionStatusResponse>> {
    let Some(req) = session_status_request(args, stdin_json) else {
        return Ok(None);
    };

    let bytes = transport::exchange(
        args,
        "ReportSessionStatus",
        req.encode_to_vec(),
        transport::REPORT_TIMEOUT,
    )
    .await?;
    let response = ReportSessionStatusResponse::decode(&bytes[..])
        .map_err(|e| anyhow::anyhow!("decode ReportSessionStatusResponse: {e}"))?;
    Ok(Some(response))
}

/// Send a `ReportAgentActivity` RPC carrying the tool payload of a tool-use hook.
///
/// Returns `Ok(())` without contacting the daemon for non-tool events (the mapping yields `None`).
async fn report_agent_activity(
    args: &SessionHookArgs,
    hook_event_name: &str,
    stdin_json: &str,
) -> anyhow::Result<()> {
    let Some(req) = agent_activity_request(
        hook_event_name,
        stdin_json,
        &args.session,
        &args.hook_token,
        &args.os_user,
    ) else {
        return Ok(());
    };

    transport::deliver(args, "ReportAgentActivity", req.encode_to_vec()).await
}

mod transport;
pub use transport::*;

/// Pure mapping: Claude Code tool-use hook stdin JSON → a [`ReportAgentActivityRequest`], by
/// [`tddy_session_activity_api::api::hook_request::agent_activity_request`] — the one mapping, shared
/// with a target session's hook-log follower.
fn agent_activity_request(
    hook_event_name: &str,
    stdin_json: &str,
    session_id: &str,
    hook_token: &str,
    os_user: &str,
) -> Option<ReportAgentActivityRequest> {
    tddy_session_activity_api::api::hook_request::agent_activity_request(
        hook_event_name,
        stdin_json,
        session_id,
        hook_token,
        os_user,
    )
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION_ID: &str = "sess-1";

    /// A Cursor hook command's arguments, as `cursor-hooks-json` bakes them on the host.
    fn hook_args(daemon_socket: Option<&str>) -> SessionHookArgs {
        SessionHookArgs {
            session: SESSION_ID.to_string(),
            daemon: "http://127.0.0.1:8899".to_string(),
            daemon_socket: daemon_socket.map(std::path::PathBuf::from),
            os_user: OS_USER.to_string(),
            hook_token: HOOK_TOKEN.to_string(),
            event: String::new(),
            await_answer: false,
            await_timeout_secs: DEFAULT_AWAIT_TIMEOUT_SECS,
            protocol: HookProtocol::Claude,
            orchestrator_guard: false,
            mcp_cache_dir: None,
        }
    }

    #[test]
    fn a_hook_in_a_jail_reports_over_the_sandbox_tool_ipc_socket_whatever_its_command_names() {
        // When
        let transport = transport::hook_transport(
            &hook_args(Some("/var/folders/T/tddy-agent-tools.sock")),
            Some(std::path::Path::new("/jail/tmp/tool-ipc.sock")),
        );

        // Then
        assert_eq!(
            transport,
            HookTransport::SandboxIpc(std::path::PathBuf::from("/jail/tmp/tool-ipc.sock"))
        );
    }

    #[test]
    fn a_hook_on_the_host_reports_over_the_daemon_socket_it_was_given() {
        // When
        let transport = transport::hook_transport(
            &hook_args(Some("/var/folders/T/tddy-agent-tools.sock")),
            None,
        );

        // Then
        assert_eq!(
            transport,
            HookTransport::DaemonSocket(std::path::PathBuf::from(
                "/var/folders/T/tddy-agent-tools.sock"
            ))
        );
    }

    #[test]
    fn a_hook_given_no_socket_outside_a_jail_reports_over_http() {
        // When
        let transport = transport::hook_transport(&hook_args(None), None);

        // Then
        assert_eq!(
            transport,
            HookTransport::Http("http://127.0.0.1:8899".to_string())
        );
    }
    const HOOK_TOKEN: &str = "tok-1";
    const OS_USER: &str = "alice";

    /// Map a hook stdin JSON to an agent-activity request with the standard test identity.
    fn map(hook_event_name: &str, stdin_json: &str) -> Option<ReportAgentActivityRequest> {
        agent_activity_request(hook_event_name, stdin_json, SESSION_ID, HOOK_TOKEN, OS_USER)
    }

    /// A `PreToolUse` hook carries `tool_name` + `tool_input`, so it maps to a request whose
    /// `input_json` is the serialized tool input and whose `result_json` is empty (no response
    /// yet).
    #[test]
    fn pre_tool_use_maps_tool_input_with_empty_result() {
        // Given
        let stdin_json = r#"{"hook_event_name":"PreToolUse","tool_name":"Read","tool_input":{"path":"src/main.rs"}}"#;

        // When
        let req = map("PreToolUse", stdin_json).expect("PreToolUse must produce a request");

        // Then
        assert_eq!(req.event, "PreToolUse");
        assert_eq!(req.tool_name, "Read");
        assert_eq!(req.input_json, r#"{"path":"src/main.rs"}"#);
        assert_eq!(req.result_json, "");
        assert!(!req.is_error);
        assert_eq!(req.error_message, "");
        assert_eq!(req.session_id, SESSION_ID);
        assert_eq!(req.hook_token, HOOK_TOKEN);
        assert_eq!(req.os_user, OS_USER);
    }

    /// A `PostToolUse` hook carries `tool_response`, so it maps to a request whose `result_json`
    /// is the serialized response.
    #[test]
    fn post_tool_use_maps_tool_response_into_result_json() {
        // Given
        let stdin_json = r#"{"hook_event_name":"PostToolUse","tool_name":"Read","tool_input":{"path":"src/main.rs"},"tool_response":{"content":"fn main() {}"}}"#;

        // When
        let req = map("PostToolUse", stdin_json).expect("PostToolUse must produce a request");

        // Then
        assert_eq!(req.event, "PostToolUse");
        assert_eq!(req.tool_name, "Read");
        assert_eq!(req.result_json, r#"{"content":"fn main() {}"}"#);
        assert!(!req.is_error);
        assert_eq!(req.error_message, "");
    }

    /// A `PostToolUse` response carrying a non-empty `error` string is reported as an error.
    #[test]
    fn post_tool_use_with_error_response_is_reported_as_error() {
        // Given
        let stdin_json = r#"{"hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{"command":"false"},"tool_response":{"error":"command failed"}}"#;

        // When
        let req = map("PostToolUse", stdin_json).expect("PostToolUse must produce a request");

        // Then
        assert!(req.is_error);
        assert_eq!(req.error_message, "command failed");
    }

    /// A non-tool event (e.g. `Stop`) carries no tool payload, so no agent-activity report is
    /// produced.
    #[test]
    fn non_tool_event_produces_no_request() {
        // Given
        let stdin_json = r#"{"hook_event_name":"Stop","session_id":"s"}"#;

        // When
        let req = map("Stop", stdin_json);

        // Then
        assert_eq!(
            req, None,
            "Stop is not a tool event and must not be reported"
        );
    }

    /// `AskUserQuestion` is a question, not a tool call: its `PreToolUse` leaves no call for a
    /// `PostToolUse` to complete when the operator declines it, so it is not reported as one
    /// (`#home-inbox` 3/8).
    #[test]
    fn a_pre_tool_use_of_ask_user_question_is_not_reported_as_a_tool_call() {
        // Given
        let stdin_json = r#"{"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[]}}"#;

        // When
        let req = map("PreToolUse", stdin_json);

        // Then
        assert_eq!(
            req, None,
            "a question must not leave a running row or a pending call"
        );
    }

    /// Nor is its `PostToolUse`: with no pending call to pair with, it would append an unpaired
    /// `completed` row under a fresh id, which nothing reads (`#home-inbox` 3/8).
    #[test]
    fn a_post_tool_use_of_ask_user_question_is_not_reported_as_a_tool_call() {
        // Given
        let stdin_json = r#"{"hook_event_name":"PostToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[]},"tool_response":{"answers":[]}}"#;

        // When
        let req = map("PostToolUse", stdin_json);

        // Then
        assert_eq!(
            req, None,
            "a question must not leave an unpaired completed row in the activity log"
        );
    }

    /// Muse's `request_user_input` is a question, not a tool call either: neither of its hooks is
    /// reported as one, as for `AskUserQuestion`.
    #[test]
    fn neither_hook_of_request_user_input_is_reported_as_a_tool_call() {
        // Given
        let pre = r#"{"hook_event_name":"PreToolUse","tool_name":"request_user_input","tool_input":{"questions":[]}}"#;
        let post = r#"{"hook_event_name":"PostToolUse","tool_name":"request_user_input","tool_input":{"questions":[]},"tool_response":{}}"#;

        // When
        let requests = (map("PreToolUse", pre), map("PostToolUse", post));

        // Then
        assert_eq!(
            requests,
            (None, None),
            "a question must leave neither a pending call nor an unpaired row"
        );
    }
}
