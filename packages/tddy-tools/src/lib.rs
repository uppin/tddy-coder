//! tddy-tools library: the MCP server and the CLI's supporting surface.
//!
//! The binary is the primary interface. JSON Schema validation and the goal registry it serves
//! `get-schema` / `list-schemas` from live in `tddy_workflow_recipes::{schema, schema_manifest}`,
//! next to the `goals.json` they are generated from. The toolcall relay client port and the CLI's
//! request/response wire shapes are `tddy_toolcall_api`'s; what implements the client, and the
//! session-action engine, is handed to this library by its program ([`host_ports`]). So are the way
//! to this session's daemon and the runner of the agents defined in this process
//! ([`session_ports`]): this library names their interfaces only. The live agent roster
//! ([`session_agents`]) and the subagent conversation runtime ([`subagent_runtime`]) are this
//! crate's.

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
pub mod report_cli;
mod reset_worktree_choice;
pub mod restructure_tools;
pub mod send_cli;
pub mod server;
pub mod session_actions_cli;
/// The live roster of agents attached to a session: what the daemon says is attached, what those
/// agents have taken over, and the conversation RPCs that reach the ones this process cannot run.
pub mod session_agents;
pub mod session_context;
pub mod session_hook;
pub mod session_ports;
pub mod session_source;
mod subagent_diff;
mod subagent_end;
mod subagent_pull;
/// Every conversation a session has open with a subagent, and what each has spent.
pub mod subagent_runtime;
mod sync_worktree_choice;
pub mod tool_list_announcer;
mod worktree_answer;
mod worktree_reset_port;
pub mod worktree_route;
mod worktree_sync_port;

/// The next revision a test publishes on the agent roster. The roster is process-wide and drops a
/// snapshot older than the one it holds, so every test that publishes takes its revision here: with a
/// number of its own, a test run after one that used a higher number would publish nothing.
#[cfg(test)]
pub(crate) fn next_roster_rev() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_REV: AtomicU64 = AtomicU64::new(1_000);
    NEXT_REV.fetch_add(1, Ordering::SeqCst)
}
