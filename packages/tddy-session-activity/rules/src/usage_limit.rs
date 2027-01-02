//! Whether an agent's turn stopped on a usage limit (`#queue-truth` 8/12).
//!
//! Claude Code reports a turn that ended on an API error as a `StopFailure` hook event. This rule
//! reads that event's fields and says whether the error was a usage limit, with the reset time the
//! error text names. An ordinary `Stop` is never a usage limit, and no other source is guessed from.

use std::collections::HashMap;

/// The hook event Claude Code reports a turn that ended on an API error as.
pub const STOP_FAILURE_EVENT: &str = "StopFailure";

/// The `error` a `StopFailure` carries for a rate or usage limit. Claude Code uses it for a server
/// throttling requests as well, which is not the account's limit — the text tells them apart.
const RATE_LIMIT_ERROR: &str = "rate_limit";

/// The `StopFailure` fields that hold the error's text, in the order they are read: the error's
/// details, the documented message, then the agent's last words (the CLI prints the limit there).
const ERROR_TEXT_FIELDS: [&str; 3] = ["error_details", "error_message", "last_assistant_message"];

/// What Claude Code says when the account's limit stopped the turn, matched lower-cased.
const USAGE_LIMIT_PHRASES: [&str; 2] = ["usage limit", "hit your limit"];

/// What Claude Code says when the *server* is throttling requests: it contains a usage-limit phrase
/// and is not one.
const NOT_THE_ACCOUNTS_LIMIT: &str = "not your usage limit";

/// What stopped a turn that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopFailureKind {
    /// A usage limit; `resets_at` is the reset time as the agent gave it (e.g. `15:00`).
    UsageLimited { resets_at: Option<String> },
    /// Any other API error, with the text the agent gave.
    Other { reason: String },
}

/// Classify a hook event: `None` for any event but [`STOP_FAILURE_EVENT`]. `fields` are the event's
/// top-level string fields (`hook_event_fields`), which name the event in `hook_event_name`.
pub fn classify_stop(fields: &HashMap<String, String>) -> Option<StopFailureKind> {
    let event = fields.get("hook_event_name").map_or("", String::as_str);
    classify_failure(event, fields)
}

/// [`classify_stop`] for an event whose name the caller already resolved — a hook command may bake
/// the event name in (`--event`) when the payload names none.
pub fn classify_failure(event: &str, fields: &HashMap<String, String>) -> Option<StopFailureKind> {
    if event != STOP_FAILURE_EVENT {
        return None;
    }
    let text = error_text(fields);
    let is_rate_limit = fields.get("error").map(String::as_str) == Some(RATE_LIMIT_ERROR);
    if is_rate_limit && names_the_accounts_limit(text) {
        return Some(StopFailureKind::UsageLimited {
            resets_at: resets_at_in(text),
        });
    }
    let reason = if text.is_empty() {
        fields.get("error").cloned().unwrap_or_default()
    } else {
        text.to_string()
    };
    Some(StopFailureKind::Other { reason })
}

/// The reset time a line of text names after `resets` — `resets 15:00` → `15:00`,
/// `resets 3pm (Europe/Vilnius)` → `3pm (Europe/Vilnius)` — or `None` when it names none.
pub fn resets_at_in(text: &str) -> Option<String> {
    let lowered = text.to_ascii_lowercase();
    let after = &text[lowered.find("resets ")? + "resets ".len()..];
    let mut words = after.split_whitespace();
    let time = words.next()?.trim_end_matches(['.', ',', ';']);
    if time.is_empty() {
        return None;
    }
    match words.next().filter(|zone| zone.starts_with('(')) {
        Some(zone) => Some(format!("{time} {}", zone.trim_end_matches(['.', ',', ';']))),
        None => Some(time.to_string()),
    }
}

/// The instant a reset time names, as epoch milliseconds: the next time the clock of `utc_offset_secs`
/// reads `resets_at` after `now_unix_ms`. It reads `15:00`, `3pm` and `3:30pm`; anything else — a
/// time zone in parentheses, which needs a zone database, or text that is no time — names no instant,
/// and none is guessed (`None`).
pub fn resets_at_unix_ms(resets_at: &str, now_unix_ms: u64, utc_offset_secs: i32) -> Option<u64> {
    if resets_at.contains('(') {
        return None;
    }
    let lowered = resets_at.trim().to_ascii_lowercase();
    let (clock, pm) = match (lowered.strip_suffix("am"), lowered.strip_suffix("pm")) {
        (Some(clock), _) => (clock, Some(false)),
        (_, Some(clock)) => (clock, Some(true)),
        _ => (lowered.as_str(), None),
    };
    let (hour, minute) = match clock.trim().split_once(':') {
        Some((hour, minute)) => (number(hour)?, number(minute)?),
        None => (number(clock.trim())?, 0),
    };
    let hour = match pm {
        Some(pm) if (1..=12).contains(&hour) => hour % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None => hour,
    };
    if hour > 23 || minute > 59 {
        return None;
    }
    let offset = i64::from(utc_offset_secs);
    let local_now = i64::try_from(now_unix_ms / 1000).ok()? + offset;
    let mut local_reset =
        local_now.div_euclid(SECS_PER_DAY) * SECS_PER_DAY + hour * 3600 + minute * 60;
    if local_reset <= local_now {
        local_reset += SECS_PER_DAY;
    }
    u64::try_from((local_reset - offset) * 1000).ok()
}

const SECS_PER_DAY: i64 = 86_400;

/// A number of plain digits, else `None` (no sign, no spaces).
fn number(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The text of the event's error: the first non-empty field of [`ERROR_TEXT_FIELDS`], or empty.
fn error_text(fields: &HashMap<String, String>) -> &str {
    ERROR_TEXT_FIELDS
        .iter()
        .filter_map(|name| fields.get(*name))
        .map(String::as_str)
        .find(|text| !text.trim().is_empty())
        .unwrap_or("")
}

fn names_the_accounts_limit(text: &str) -> bool {
    let lowered = text.to_lowercase();
    !lowered.contains(NOT_THE_ACCOUNTS_LIMIT)
        && USAGE_LIMIT_PHRASES
            .iter()
            .any(|phrase| lowered.contains(phrase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reset_time_is_the_word_after_resets() {
        assert_eq!(
            resets_at_in("You've hit your limit · resets 15:00"),
            Some("15:00".to_string())
        );
    }

    #[test]
    fn a_time_zone_in_parentheses_stays_with_the_time() {
        assert_eq!(
            resets_at_in("Usage limit reached. Resets 3pm (Europe/Vilnius)."),
            Some("3pm (Europe/Vilnius)".to_string())
        );
    }

    #[test]
    fn text_without_a_reset_names_no_time() {
        assert_eq!(resets_at_in("Usage limit reached"), None);
        assert_eq!(resets_at_in("it resets "), None);
    }

    /// 2027-01-01 12:00:00 UTC.
    const NOON_UTC_MS: u64 = 1_798_804_800_000;

    #[test]
    fn a_24_hour_time_later_today_is_today() {
        assert_eq!(
            resets_at_unix_ms("15:00", NOON_UTC_MS, 0),
            Some(NOON_UTC_MS + 3 * 3_600_000)
        );
    }

    #[test]
    fn a_time_already_past_is_tomorrow() {
        assert_eq!(
            resets_at_unix_ms("09:30", NOON_UTC_MS, 0),
            Some(NOON_UTC_MS + 21 * 3_600_000 + 30 * 60_000)
        );
    }

    #[test]
    fn the_clock_is_read_in_the_offset_given() {
        // 12:00 UTC is 14:00 at +02:00, so 15:00 there is one hour away.
        assert_eq!(
            resets_at_unix_ms("15:00", NOON_UTC_MS, 2 * 3600),
            Some(NOON_UTC_MS + 3_600_000)
        );
    }

    #[test]
    fn a_12_hour_time_reads_with_its_meridiem() {
        assert_eq!(
            resets_at_unix_ms("3pm", NOON_UTC_MS, 0),
            resets_at_unix_ms("15:00", NOON_UTC_MS, 0)
        );
        assert_eq!(
            resets_at_unix_ms("3:30pm", NOON_UTC_MS, 0),
            Some(NOON_UTC_MS + 3 * 3_600_000 + 30 * 60_000)
        );
        assert_eq!(
            resets_at_unix_ms("12am", NOON_UTC_MS, 0),
            Some(NOON_UTC_MS + 12 * 3_600_000)
        );
    }

    #[test]
    fn a_time_with_a_zone_or_no_time_names_no_instant() {
        assert_eq!(
            resets_at_unix_ms("3pm (Europe/Vilnius)", NOON_UTC_MS, 0),
            None
        );
        assert_eq!(resets_at_unix_ms("soon", NOON_UTC_MS, 0), None);
        assert_eq!(resets_at_unix_ms("25:00", NOON_UTC_MS, 0), None);
        assert_eq!(resets_at_unix_ms("13pm", NOON_UTC_MS, 0), None);
        assert_eq!(resets_at_unix_ms("", NOON_UTC_MS, 0), None);
    }
}
