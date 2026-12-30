//! The session id the runner reads from its own process's environment.

use tddy_sandbox_api::api::session_id_from;

/// Session id for sandbox or remote MCP tool dispatch, read from this process's environment:
/// `TDDY_SANDBOX_SESSION_ID`, else `TDDY_REMOTE_SESSION_ID`, else empty.
pub fn session_id_from_env() -> String {
    session_id_from(|name| std::env::var(name).ok())
}
