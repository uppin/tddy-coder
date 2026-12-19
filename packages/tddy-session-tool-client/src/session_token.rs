//! Keeping a session agent's own token alive for as long as its `tddy-tools --mcp` runs.
//!
//! The daemon hands the agent a token in `TDDY_REMOTE_SESSION_TOKEN` that lives
//! `tddy_github::AGENT_TOKEN_TTL` (24 h). Nothing used to replace it, so an agent that outlived it
//! lost every tool at once. An orchestrator has no shell, so that was a dead end (session
//! `01a20f10`, 2026-11-27). This module renews the token over the daemon route while it is still
//! valid, and every later call carries the renewed one ([`current_session_token`]).
//!
//! Renewal goes to the agent's **own** daemon, the one that signed the token. The request names no
//! `daemon_instance_id`, so nothing forwards it: a codebase host cannot renew a token another host
//! issued.

use std::sync::RwLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{detect_session_tool_transport, SessionToolEnvelope, SessionToolTransport};

/// The reserved exec-tool name the daemon answers with a renewed agent token. It is not a tool: no
/// listing offers it, and the daemon answers it before routing (`tddy-daemon-rpc`'s
/// `ExecToolRpcHandler::execute_tool`).
pub const RENEW_AGENT_SESSION_TOKEN_TOOL: &str = "tddy.token.RenewAgentSession";

/// The environment variable naming the owner-only file where the daemon writes and periodically
/// renews this local session's agent token (`<session_dir>/agent-session-token`).
pub const SESSION_TOKEN_FILE_ENV: &str = "TDDY_REMOTE_SESSION_TOKEN_FILE";

/// Renew once less than this much life is left. A quarter of the 24 h TTL leaves room for a laptop
/// that sleeps through several checks.
pub const RENEWAL_MARGIN: Duration = Duration::from_secs(6 * 3600);

/// How often the renewal loop checks.
pub const RENEWAL_CHECK_INTERVAL: Duration = Duration::from_secs(15 * 60);

/// What one renewal check did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenewalOutcome {
    /// The token has more than the margin left.
    NotDue,
    /// The daemon issued a new token, which every later call now carries.
    Renewed { expires_at_unix: u64 },
    /// This process reaches no daemon that issues agent tokens: a sandbox socket (authenticated by
    /// the connection) or a room transport.
    NotRenewable,
}

static RENEWED_TOKEN: RwLock<Option<String>> = RwLock::new(None);

/// The token held in the file named by [`SESSION_TOKEN_FILE_ENV`], when that variable is set and
/// the file holds a non-blank token. An unset variable or a missing, unreadable or blank file is
/// "no file token", never an invented one.
fn token_from_file(lookup: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let path = lookup(SESSION_TOKEN_FILE_ENV).filter(|p| !p.trim().is_empty())?;
    match std::fs::read_to_string(&path) {
        Ok(contents) => Some(contents.trim().to_string()).filter(|t| !t.is_empty()),
        Err(e) => {
            log::warn!("session token file {path} is not readable: {e}");
            None
        }
    }
}

/// Resolve the token a tool call carries from `lookup` (the process environment in production) and
/// any `in_memory_renewed` token: of the token in the file named by [`SESSION_TOKEN_FILE_ENV`] and
/// `in_memory_renewed`, the one that expires last (the file's on a tie, since the daemon
/// maintains it); only when neither exists, `TDDY_REMOTE_SESSION_TOKEN`. The daemon-maintained
/// file therefore outranks the spawn env token: the daemon sets both together for one session, and
/// the file only ever holds a token at least as fresh as the one it was spawned with.
pub fn resolve_current_session_token(
    lookup: &dyn Fn(&str) -> Option<String>,
    in_memory_renewed: Option<&str>,
) -> String {
    let from_file = token_from_file(lookup);
    let in_memory = in_memory_renewed
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string);
    let expiry = |token: &str| tddy_github::SessionTokenVerifier::unverified_expiry(token);
    match (from_file, in_memory) {
        (Some(file), Some(memory)) => {
            if expiry(&memory) > expiry(&file) {
                memory
            } else {
                file
            }
        }
        (Some(token), None) | (None, Some(token)) => token,
        (None, None) => lookup("TDDY_REMOTE_SESSION_TOKEN").unwrap_or_default(),
    }
}

/// The token tool calls carry: the daemon-maintained token file when configured, else the latest
/// in-process renewal's, else the one the agent was spawned with.
pub fn current_session_token() -> String {
    let renewed = RENEWED_TOKEN.read().ok().and_then(|guard| guard.clone());
    resolve_current_session_token(&|name| std::env::var(name).ok(), renewed.as_deref())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Dispatch the reserved renewal call over the route this process reaches its own daemon by,
/// carrying `args`. `Ok(None)` when no route here renews: a sandbox socket (authenticated by the
/// connection) or a room transport.
async fn ask_own_daemon_to_renew(args: &serde_json::Value) -> Result<Option<String>, String> {
    let envelope_for = |session_id: String, session_token: String| SessionToolEnvelope {
        session_id,
        session_token,
        daemon_instance_id: String::new(),
    };
    let answer = match detect_session_tool_transport() {
        Some(SessionToolTransport::DaemonUds {
            socket_path,
            session_id,
            session_token,
            ..
        }) => {
            crate::rpc_transports::dispatch_via_daemon_uds(
                &socket_path,
                &envelope_for(session_id, session_token),
                RENEW_AGENT_SESSION_TOKEN_TOOL,
                args,
            )
            .await
        }
        Some(SessionToolTransport::DaemonHttp {
            session_id,
            daemon_url,
            session_token,
            ..
        }) => {
            crate::rpc_transports::dispatch_via_daemon_http(
                &daemon_url,
                &session_id,
                &session_token,
                "",
                RENEW_AGENT_SESSION_TOKEN_TOOL,
                args,
            )
            .await
        }
        _ => return Ok(None),
    };
    Ok(Some(answer))
}

/// The renewed token and its expiry, from the daemon's answer; the error names why it refused.
fn renewed_token_from(answer: &str) -> Result<(String, u64), String> {
    let body: serde_json::Value = serde_json::from_str(answer)
        .map_err(|e| format!("token renewal answered something that is not JSON: {e}"))?;
    let (Some(token), Some(expires_at_unix)) = (
        body.get("session_token").and_then(|v| v.as_str()),
        body.get("expires_at_unix").and_then(|v| v.as_u64()),
    ) else {
        return Err(format!("token renewal refused: {answer}"));
    };
    Ok((token.to_string(), expires_at_unix))
}

/// Renew the token when `expires_at_unix` is less than `margin` away, or unknown.
pub async fn renew_session_token_if_due(
    expires_at_unix: Option<u64>,
    margin: Duration,
) -> Result<RenewalOutcome, String> {
    if let Some(expiry) = expires_at_unix {
        if expiry > now_unix() + margin.as_secs() {
            return Ok(RenewalOutcome::NotDue);
        }
    }
    let Some(answer) = ask_own_daemon_to_renew(&serde_json::json!({})).await? else {
        return Ok(RenewalOutcome::NotRenewable);
    };
    let (token, expires_at_unix) = renewed_token_from(&answer)?;
    *RENEWED_TOKEN
        .write()
        .map_err(|_| "the renewed-token slot is poisoned".to_string())? = Some(token);
    Ok(RenewalOutcome::Renewed { expires_at_unix })
}

/// Renew this process's agent token for as long as it runs: once at start, when its expiry is not
/// yet known, then whenever less than [`RENEWAL_MARGIN`] is left. A failed renewal is logged and
/// retried at the next check. The loop ends when the process reaches no daemon that renews.
pub fn spawn_session_token_renewal() -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut expires_at_unix = None;
        let mut checks = tokio::time::interval(RENEWAL_CHECK_INTERVAL);
        loop {
            checks.tick().await;
            match renew_session_token_if_due(expires_at_unix, RENEWAL_MARGIN).await {
                Ok(RenewalOutcome::NotDue) => {}
                Ok(RenewalOutcome::Renewed {
                    expires_at_unix: at,
                }) => {
                    log::info!("session token renewed; it now expires at unix {at}");
                    expires_at_unix = Some(at);
                }
                Ok(RenewalOutcome::NotRenewable) => {
                    log::debug!("no daemon route renews this session's token; not renewing");
                    return;
                }
                Err(e) => log::warn!("session token renewal failed, retrying next check: {e}"),
            }
        }
    })
}
