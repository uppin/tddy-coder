//! The line between a session's agent being **active** (mid-turn) and **idle**, and the
//! transition a reported status makes across it (`#automations` 1/4).
//!
//! A session is active while its reported status is `Running` or `ExecutingTool`; any other status
//! (`Started`, `WaitingForInput`, `Done`), or none, is idle; `Ended` is neither — its agent is gone.
//! The `ReportSessionStatus` handler compares the status it held with the one reported and
//! publishes the transition, if any, as a `BecameIdle` / `BecameActive` notification.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-session-idle-transitions.md

/// Where a session's agent stands, as its last reported status says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityPhase {
    /// Mid-turn: `Running` or `ExecutingTool`.
    Active,
    /// Live and not mid-turn — or never reported.
    Idle,
    /// The agent ended.
    Gone,
}

/// A crossing of the active/idle line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleTransition {
    /// Active (or gone, or never reported) → idle.
    BecameIdle,
    /// Idle (or gone, or never reported) → active.
    BecameActive,
}

impl IdleTransition {
    /// The watch kind the transition is matched as: `became_idle` / `became_active`.
    pub fn watch_kind_name(self) -> &'static str {
        // TODO(idle-transitions): implement
        todo!("IdleTransition::watch_kind_name")
    }
}

/// The phase a session whose last reported status is `status` is in.
pub fn phase_of(status: Option<&str>) -> ActivityPhase {
    let _ = status;
    // TODO(idle-transitions): implement
    todo!("phase_of")
}

/// The transition `reported` makes from `previous`, or `None` when it stays on its side of the
/// line or reports the agent's end.
pub fn transition(previous: Option<&str>, reported: &str) -> Option<IdleTransition> {
    let _ = (previous, reported);
    // TODO(idle-transitions): implement
    todo!("transition")
}
