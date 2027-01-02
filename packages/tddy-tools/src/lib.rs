//! tddy-tools library: the MCP server and the CLI's supporting surface.
//!
//! The binary is the primary interface. JSON Schema validation and the goal registry it serves
//! `get-schema` / `list-schemas` from live in `tddy_workflow_recipes::{schema, schema_manifest}`,
//! next to the `goals.json` they are generated from. The toolcall relay client port and the CLI's
//! request/response wire shapes are `tddy_toolcall_api`'s; what implements the client, and the
//! session-action engine, is handed to this library by its program ([`host_ports`]). Reaching this session's daemon — transport detection and tool dispatch over the sandbox
//! socket, daemon HTTP or LiveKit RPC — is `tddy_session_tool_client`, re-exported below so the
//! modules that dispatch through it, and the suites that drive it, keep one spelling. The live
//! agent roster and the subagent conversation runtime are `tddy_discovery::{roster,
//! subagent_runtime}` for the same reason — this crate advertises those tools and no longer
//! implements them.

mod action_authoring;
pub mod action_tools;
pub mod cli;
pub mod exec_tool_admission;
pub mod git_ssh;
pub mod github_credential;
pub mod github_pr;
pub mod host_ports;
pub mod index_client;
pub mod index_console;
pub mod list_models;
pub mod mcp_primitives;
pub mod monitor_cli;
pub mod notify_cli;
pub mod permission_answer_arg;
pub mod permission_deferral_arg;
pub mod pty_relay;
mod pull_ledger;
pub mod remote_cli;
pub mod rename_session_cli;
mod reset_worktree_choice;
pub mod restructure_tools;
pub mod send_cli;
pub mod server;
pub mod session_actions_cli;
pub mod session_context;
pub mod session_hook;
pub mod session_source;
mod subagent_diff;
mod subagent_end;
mod subagent_pull;
mod sync_worktree_choice;
pub mod tool_list_announcer;
mod worktree_answer;
mod worktree_reset_port;
pub mod worktree_route;
mod worktree_sync_port;

/// The in-session tool client, re-exported at the path it was reached by while it lived here.
pub use tddy_session_tool_client as session_tool_client;

/// The session's live agent roster, re-exported at the path it was reached by while it lived here.
///
/// It is `tddy_discovery::roster` now: every type it manipulates is that crate's, and it needs
/// `tddy-service`'s roster protos, which `tddy-discovery` can depend on and `tddy-core` cannot.
pub use tddy_discovery::roster as session_agents;

/// The next revision a test publishes on the agent roster. The roster is process-wide and drops a
/// snapshot older than the one it holds, so every test that publishes takes its revision here: with a
/// number of its own, a test run after one that used a higher number would publish nothing.
#[cfg(test)]
pub(crate) fn next_roster_rev() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_REV: AtomicU64 = AtomicU64::new(1_000);
    NEXT_REV.fetch_add(1, Ordering::SeqCst)
}
