//! Pure session-activity rules: no I/O, no implementation, no dependency but the serde crates.
//!
//! They live here so a caller that needs only the rules takes no edge onto the
//! session-activity implementation:
//!
//! - [`codebase_connection`] — the split session a codebase host is watched for.
//! - [`managed_worktree`] — whether a worktree sits under the daemon's managed layout.
//! - [`hook_status`] — the granular status a reported hook carries and the event-to-status mapping,
//!   moved here from `tddy-changeset` (which re-exports it at its old paths).
//! - [`idle_transitions`] — the line between a session's agent being active and idle, and the
//!   transition a reported status makes across it.
//! - [`antigravity_guard`] — the pure `PreToolUse` orchestrator guard policy for Antigravity CLI.
//! - [`activity_filter`], [`path_grants`], [`path_access`], [`notification_relay`],
//!   [`pull_requests`], [`session_messages`], [`orchestrator_presence`] — the values and checks a
//!   watch, an access request, the relay, a message and a presence question are made of.
//! - [`usage_limit`] — whether an agent's failed turn stopped on a usage limit, and when it resets.

pub mod activity_filter;
pub mod antigravity_guard;
pub mod codebase_connection;
pub mod hook_status;
pub mod idle_transitions;
pub mod managed_worktree;
pub mod notification_relay;
pub mod orchestrator_presence;
pub mod path_access;
pub mod path_grants;
pub mod pull_requests;
pub mod session_messages;
pub mod usage_limit;
