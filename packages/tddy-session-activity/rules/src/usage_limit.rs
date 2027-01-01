//! Whether an agent's turn stopped on a usage limit (`#queue-truth` 8/12).
//!
//! Claude Code reports a turn that ended on an API error as a `StopFailure` hook event. This rule
//! reads that event's fields and says whether the error was a usage limit, with the reset time the
//! error text names. An ordinary `Stop` is never a usage limit, and no other source is guessed from.

use std::collections::HashMap;

/// The hook event Claude Code reports a turn that ended on an API error as.
pub const STOP_FAILURE_EVENT: &str = "StopFailure";

/// What stopped a turn that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopFailureKind {
    /// A usage limit; `resets_at` is the reset time as the agent gave it (e.g. `15:00`).
    UsageLimited { resets_at: Option<String> },
    /// Any other API error, with the text the agent gave.
    Other { reason: String },
}

/// Classify a hook event: `None` for any event but [`STOP_FAILURE_EVENT`]. `fields` are the event's
/// top-level string fields (`hook_event_fields`).
pub fn classify_stop(fields: &HashMap<String, String>) -> Option<StopFailureKind> {
    // TODO(usage-limit): implement
    let _ = fields;
    None
}
