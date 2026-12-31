//! When a time trigger runs next.

use chrono::{Local, TimeZone};
use croner::parser::{CronParser, Seconds};
use croner::Cron;

use crate::api::error::AutomationError;
use crate::limits::{
    EVENT_KINDS, EXCLUDED_EVENT_KINDS, MAX_EVENT_DELAY_SECS, MAX_INTERVAL_SECS, MIN_INTERVAL_SECS,
};
use crate::model::Trigger;

/// Refuse a trigger that can never run: a cron expression that does not parse as 5 fields, an
/// interval outside [`crate::limits::MIN_INTERVAL_SECS`]..=[`crate::limits::MAX_INTERVAL_SECS`], or
/// an event trigger no event can arm (see [`validate_event_trigger`]).
/// The refusal names the expression, the bound, or the offending field.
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
        Trigger::Event {
            kinds,
            session_ids,
            delay_secs,
            ..
        } => validate_event_trigger(kinds, session_ids, *delay_secs, &trigger.cancel_on_kinds()),
    }
}

/// An event trigger needs at least one kind and one session, only kinds an event trigger may ask
/// for (a `cancel_on` kind included), and a delay of at most a day.
fn validate_event_trigger(
    kinds: &[String],
    session_ids: &[String],
    delay_secs: u64,
    cancel_on: &[String],
) -> Result<(), AutomationError> {
    if kinds.is_empty() {
        return Err(AutomationError::InvalidTrigger(
            "an event trigger needs kinds: at least one session event kind".to_string(),
        ));
    }
    for kind in kinds.iter().chain(cancel_on) {
        validate_event_kind(kind)?;
    }
    if session_ids.is_empty() || session_ids.iter().any(|id| id.trim().is_empty()) {
        return Err(AutomationError::InvalidTrigger(
            "an event trigger needs session_ids: at least one session, none of them empty"
                .to_string(),
        ));
    }
    if delay_secs > MAX_EVENT_DELAY_SECS {
        return Err(AutomationError::InvalidTrigger(format!(
            "a delay of {delay_secs} seconds is above {MAX_EVENT_DELAY_SECS} seconds"
        )));
    }
    Ok(())
}

fn validate_event_kind(kind: &str) -> Result<(), AutomationError> {
    if EXCLUDED_EVENT_KINDS.contains(&kind) {
        return Err(AutomationError::InvalidTrigger(format!(
            "the event kind {kind:?} is high-volume or owner-only, and no event trigger takes it"
        )));
    }
    if !EVENT_KINDS.contains(&kind) {
        return Err(AutomationError::InvalidTrigger(format!(
            "unknown event kind {kind:?}: kinds are {}",
            EVENT_KINDS.join(", ")
        )));
    }
    Ok(())
}

/// When `trigger` first runs after `after_unix_ms`: [`next_run_after`] for a time trigger, `None`
/// for an event trigger, which runs when an event arms it and has no schedule.
pub fn next_run(
    trigger: &Trigger,
    after_unix_ms: u64,
    set_at_unix_ms: u64,
) -> Result<Option<u64>, AutomationError> {
    match trigger {
        Trigger::Event { .. } => validate_trigger(trigger).map(|()| None),
        Trigger::Cron { .. } | Trigger::Interval { .. } => {
            next_run_after(trigger, after_unix_ms, set_at_unix_ms).map(Some)
        }
    }
}

/// The first time a time trigger runs strictly after `after_unix_ms`. An interval runs at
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
        Trigger::Event { .. } => Err(AutomationError::InvalidTrigger(
            "an event trigger has no schedule: it runs when an event arms it".to_string(),
        )),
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
