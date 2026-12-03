//! When a time trigger runs next.

use chrono::{Local, TimeZone};
use croner::parser::{CronParser, Seconds};
use croner::Cron;

use crate::error::AutomationError;
use crate::limits::{MAX_INTERVAL_SECS, MIN_INTERVAL_SECS};
use crate::model::Trigger;

/// Refuse a trigger that can never run: a cron expression that does not parse as 5 fields, or an
/// interval outside [`crate::limits::MIN_INTERVAL_SECS`]..=[`crate::limits::MAX_INTERVAL_SECS`].
/// The refusal names the expression or the bound.
pub fn validate_trigger(trigger: &Trigger) -> Result<(), AutomationError> {
    match trigger {
        Trigger::Cron { expression } => parse_cron(expression).map(|_| ()),
        Trigger::Interval { every_secs } => {
            if (MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS).contains(every_secs) {
                Ok(())
            } else {
                Err(AutomationError::InvalidTrigger(format!(
                    "an interval of {every_secs} seconds is outside {MIN_INTERVAL_SECS}..={MAX_INTERVAL_SECS} seconds"
                )))
            }
        }
    }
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
    validate_trigger(trigger)?;
    match trigger {
        Trigger::Interval { every_secs } => {
            let period_ms = every_secs * 1_000;
            let elapsed = after_unix_ms.saturating_sub(set_at_unix_ms);
            Ok(set_at_unix_ms + (elapsed / period_ms + 1) * period_ms)
        }
        Trigger::Cron { expression } => {
            let cron = parse_cron(expression)?;
            let after = i64::try_from(after_unix_ms)
                .ok()
                .and_then(|ms| Local.timestamp_millis_opt(ms).single())
                .ok_or_else(|| {
                    AutomationError::InvalidTrigger(format!(
                        "cannot place {after_unix_ms} ms in local time for {expression:?}"
                    ))
                })?;
            let next = cron.find_next_occurrence(&after, false).map_err(|e| {
                AutomationError::InvalidTrigger(format!("{expression:?} never runs: {e}"))
            })?;
            u64::try_from(next.timestamp_millis()).map_err(|_| {
                AutomationError::InvalidTrigger(format!("{expression:?} runs before the epoch"))
            })
        }
    }
}

fn parse_cron(expression: &str) -> Result<Cron, AutomationError> {
    CronParser::builder()
        .seconds(Seconds::Disallowed)
        .build()
        .parse(expression)
        .map_err(|e| {
            AutomationError::InvalidTrigger(format!(
                "{expression:?} is not a 5-field cron expression: {e}"
            ))
        })
}
