//! Session id resolution for sandbox and remote MCP tool dispatch, from this process's
//! environment. The pure rule is the rules library's [`session_id_from`]; the env lookup is what
//! stays here.

use tddy_sandbox_rules::session_id_from;

/// Session id for sandbox or remote MCP tool dispatch, read from this process's environment:
/// `TDDY_SANDBOX_SESSION_ID`, else `TDDY_REMOTE_SESSION_ID`, else empty.
pub fn session_id_from_env() -> String {
    session_id_from(|name| std::env::var(name).ok())
}
