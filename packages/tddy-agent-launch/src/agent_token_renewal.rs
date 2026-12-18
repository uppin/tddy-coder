//! Daemon-side renewal of active local CLI sessions' agent tokens on disk (`#orch-git-ssh 2/2`).
//!
//! Short-lived `tddy-tools` CLI subcommands (`send`, `monitor`, `call-tool`, `list-tools`) run in
//! fresh child processes that inherit the immutable spawn-time `TDDY_REMOTE_SESSION_TOKEN`. Once a
//! session runs past the 24 h `AGENT_TOKEN_TTL`, those calls fail `UNAUTHENTICATED` even when
//! `tddy-tools --mcp` renewed a copy in its own memory — and unmanaged workers do not run
//! `tddy-tools --mcp` at all.
//!
//! This module writes each local CLI session's minted agent token atomically (`0600`) to
//! `<session_dir>/agent-session-token`, renews it periodically before `RENEWAL_MARGIN` (6 h) via
//! [`tddy_daemon_auth::SessionTokens::renew_agent`], and stops cleanly when the session ends or
//! renewal is refused. Expired tokens are never revived, and `hook_token` never mints tokens.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_daemon_auth::SessionTokens;
use tddy_rpc::Status;
use tddy_task::CancellationToken;

/// The file inside a session's own directory (`<session_dir>/agent-session-token`) that holds the
/// session's current agent token, rewritten atomically (`0600`) on start, periodic renewal, and
/// resume.
pub const SESSION_TOKEN_FILE_NAME: &str = "agent-session-token";

/// Owner-only permissions for the persisted agent session token file.
pub const SESSION_TOKEN_FILE_MODE: u32 = 0o600;

/// Where `session_dir`'s persisted agent token lives.
#[must_use]
pub fn session_token_file_path(session_dir: &Path) -> PathBuf {
    session_dir.join(SESSION_TOKEN_FILE_NAME)
}

/// Write `token` atomically (`0600`) to `<session_dir>/agent-session-token`, returning the path.
pub fn write_session_token_file(
    _fs: &dyn tddy_fs::Fs,
    _session_dir: &Path,
    _token: &str,
) -> Result<PathBuf, Status> {
    // TODO(n2): implement — create_dir_all + write_atomic(..., Some(SESSION_TOKEN_FILE_MODE))
    Err(Status::unimplemented(
        "write_session_token_file is not implemented yet",
    ))
}

/// What one daemon-side renewal check did for an active session's token file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenRenewalStepOutcome {
    /// The token still has more than the renewal margin left; nothing was rewritten.
    NotDue,
    /// The daemon renewed the token and atomically replaced the file on disk.
    Renewed { token: String, expires_at_unix: u64 },
    /// Renewal was refused (e.g., token already expired or wrong session); the task must stop.
    Refused(String),
}

/// Run one renewal check at `now_unix`: when `current_token` has at most `margin` left before its
/// expiry, renew it through [`SessionTokens::renew_agent`] and atomically rewrite `token_file`.
/// An expired token is refused and never revived.
pub fn run_agent_token_renewal_step(
    _fs: &dyn tddy_fs::Fs,
    _tokens: &SessionTokens,
    _session_id: &str,
    _token_file: &Path,
    _current_token: &str,
    _now_unix: u64,
    _margin: Duration,
) -> Result<TokenRenewalStepOutcome, Status> {
    // TODO(n2): implement — inspect unverified_expiry, call tokens.renew_agent, rewrite atomically
    Ok(TokenRenewalStepOutcome::NotDue)
}

/// Spawn a background renewal loop for one active local session that runs
/// [`run_agent_token_renewal_step`] every `check_interval` until `cancel` is triggered or renewal
/// is refused.
#[allow(clippy::too_many_arguments)]
pub fn spawn_session_token_file_renewal(
    _fs: Arc<dyn tddy_fs::Fs>,
    _tokens: SessionTokens,
    _session_id: String,
    _token_file: PathBuf,
    _initial_token: String,
    _check_interval: Duration,
    _margin: Duration,
    cancel: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    // TODO(n2): implement — periodic tokio::time::interval loop selecting on cancel.cancelled()
    tokio::spawn(async move {
        cancel.cancelled().await;
    })
}
