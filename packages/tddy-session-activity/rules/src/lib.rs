//! Pure session-activity rules: no I/O, no implementation, no dependency but the serde crates.
//!
//! Three live here, so a caller that needs only the rules takes no edge onto the
//! session-activity implementation:
//!
//! - [`hook_status`] — the granular status a reported hook carries and the event-to-status mapping,
//!   moved here from `tddy-changeset` (which re-exports it at its old paths).
//! - [`idle_transitions`] — the line between a session's agent being active and idle, and the
//!   transition a reported status makes across it.
//! - [`antigravity_guard`] — the pure `PreToolUse` orchestrator guard policy for Antigravity CLI.

pub mod antigravity_guard;
pub mod hook_status;
pub mod idle_transitions;
