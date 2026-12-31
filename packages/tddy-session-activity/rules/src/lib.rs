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

pub mod antigravity_guard;
pub mod codebase_connection;
pub mod hook_status;
pub mod idle_transitions;
pub mod managed_worktree;
