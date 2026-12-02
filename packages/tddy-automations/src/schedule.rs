//! When a time trigger runs next.

use crate::error::AutomationError;
use crate::model::Trigger;

/// Refuse a trigger that can never run: a cron expression that does not parse as 5 fields, or an
/// interval outside [`crate::limits::MIN_INTERVAL_SECS`]..=[`crate::limits::MAX_INTERVAL_SECS`].
/// The refusal names the expression or the bound.
pub fn validate_trigger(trigger: &Trigger) -> Result<(), AutomationError> {
    let _ = trigger;
    // TODO(engine): implement
    todo!("validate_trigger")
}

/// The first time `trigger` runs strictly after `after_unix_ms`. An interval runs at
/// `set_at_unix_ms + k · every_secs` (k ≥ 1); a cron expression at its next match in the host's
/// local time zone. Runs that fell between `set_at_unix_ms` and `after_unix_ms` are not returned —
/// a missed run is skipped, never caught up.
pub fn next_run_after(
    trigger: &Trigger,
    after_unix_ms: u64,
    set_at_unix_ms: u64,
) -> Result<u64, AutomationError> {
    let _ = (trigger, after_unix_ms, set_at_unix_ms);
    // TODO(engine): implement
    todo!("next_run_after")
}
