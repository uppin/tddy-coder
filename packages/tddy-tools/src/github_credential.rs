//! The GitHub credential the agent's PR tools authenticate with — asked of the session's host at
//! call time.
//!
//! The token is **not** in this process's environment and not in a file. `tddy-tools` asks over the
//! session's own toolcall socket (`TDDY_SOCKET`); the host resolves the session's project account
//! (`tddy_accounts_records::acting_identity`) and answers per call. A refusal — no account assigned, an
//! account this host does not hold, a locked vault — arrives as the host's own words and is what the
//! PR tool returns to the agent. Nothing here reads `GITHUB_TOKEN` or `GH_TOKEN`, and with no socket
//! there is no token: the absence of a host to ask is an error, not a cue to look elsewhere.

use crate::host_ports::host_ports;

/// The token of the source the calling process's own session names: the host's `gh` for a Local gh
/// session, the `TDDY_SOCKET` host otherwise. A malformed source is an error.
///
/// `Err` carries the reason there is none, verbatim from the host when it refused. The PR tools are
/// synchronous and run on the MCP server's runtime, so the request runs on a thread of its own with
/// a runtime of its own rather than blocking inside the caller's.
pub fn github_token_for_session() -> Result<String, String> {
    let toolcall = &host_ports()?.toolcall;
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| {
                        format!("could not start a runtime to ask for a GitHub token: {e}")
                    })?
                    .block_on(toolcall.session_github_token())
            })
            .join()
            .map_err(|_| "asking for a GitHub token panicked".to_string())?
    })
}
