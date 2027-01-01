//! Catching up a target session's hook log that nobody read for a while, and the health of that
//! relay as the daemon tells it.
//!
//! When a follower (re)starts — a restarted daemon, a re-attach, a stalled follower receiving again
//! — the bytes already in the log were written while nobody read them: hours of them, at worst
//! (2027-01-01: 80 messages and about 100 turn ends and notifications). Delivered as if new, they
//! would read as a fresh wave of turn-finished events and permission prompts. So a backlog is
//! caught up, not replayed:
//!
//! - a **message** (`tddy-tools send`, [`tddy_core::REMOTE_MESSAGE_EVENT`]) is delivered at once —
//!   a message is never lost — its text prefixed `[late: sent <UTC time>] ` when the time its id
//!   carries is more than [`LATE_AFTER`] ago;
//! - a **waiting hook** (a permission request, a question) that a later hook of the backlog shows
//!   the agent moved on from — any hook but a notification — is not raised: its hook stopped
//!   waiting, and the agent asked in its own terminal. One still pending when the backlog ends is
//!   raised then, after the held status: its hook may well still wait (a new session's first
//!   prompt, logged before the follower's first look at the log);
//! - every **other hook** (status and activity) is folded into the last one, which is delivered
//!   once the backlog ends, so the session's state is current with no wave of old transitions;
//! - one [`HookRelayHealth::CaughtUp`] summary says what was done.

use crate::remote_hook_follower::HookLine;

/// How long after it was sent a message delivered from a backlog is marked late.
pub const LATE_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// The hook events that do not show an agent moved on from a waiting prompt: a notification is
/// what an agent raises *while* it waits.
const WHILE_WAITING: [&str; 2] = ["Notification", "notification"];

/// Whether a target session's hooks are being received, as the follower of its hook log tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookRelayHealth {
    /// The log grew to `log_size`, past the delivered byte `at_byte`, while the follower's streams
    /// delivered nothing; `reason` is why the last one ended.
    Stalled {
        log: String,
        at_byte: u64,
        log_size: u64,
        reason: String,
    },
    /// The follower's streams delivered nothing and the log's size could not be asked.
    Unreachable {
        log: String,
        at_byte: u64,
        reason: String,
    },
    /// After a stall or an unreachable target, hooks are received again from `at_byte`.
    Resumed { log: String, at_byte: u64 },
    /// A backlog was caught up.
    CaughtUp(BacklogSummary),
    /// No follower reads the session's hook log, and `reason` says why: nothing the session's
    /// agent reports or sends reaches this daemon.
    NotFollowed { reason: String },
}

/// What catching up one backlog did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacklogSummary {
    pub log: String,
    /// The backlog's bytes: from the first not delivered before it, to the log's size when it was
    /// told (or extended).
    pub from: u64,
    pub to: u64,
    /// Every line of the backlog, hooks or not.
    pub lines: u64,
    /// The messages delivered marked late: sent more than [`LATE_AFTER`] before.
    pub messages_late: u64,
    /// The status and activity hooks folded into the last one, which was delivered.
    pub statuses_coalesced: u64,
    /// The waiting hooks (permission requests) not raised.
    pub prompts_expired: u64,
}

impl HookRelayHealth {
    /// Whether the operator and the session's watchers must act: the session's events are not
    /// arriving. A resume and a caught-up backlog are reported as activity.
    #[must_use]
    pub fn needs_attention(&self) -> bool {
        matches!(
            self,
            Self::Stalled { .. } | Self::Unreachable { .. } | Self::NotFollowed { .. }
        )
    }

    /// The one line the session's notification reads as.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Stalled {
                log,
                at_byte,
                log_size,
                reason,
            } => format!(
                "events of this session are not arriving: its hook log {log} is stalled at byte \
                 {at_byte} of {log_size} ({reason}); its messages, turn ends and prompts wait there"
            ),
            Self::Unreachable {
                log,
                at_byte,
                reason,
            } => format!(
                "events of this session are not arriving: its hook log {log} cannot be read from \
                 byte {at_byte}: {reason}"
            ),
            Self::Resumed { log, at_byte } => {
                format!(
                    "events of this session arrive again from byte {at_byte} of its hook log {log}"
                )
            }
            Self::CaughtUp(summary) => format!(
                "caught up {} hook lines written while nobody read them (bytes {}..{} of {}): {} \
                 messages delivered late, {} status lines folded into the last one, {} expired \
                 permission prompts not raised",
                summary.lines,
                summary.from,
                summary.to,
                summary.log,
                summary.messages_late,
                summary.statuses_coalesced,
                summary.prompts_expired
            ),
            Self::NotFollowed { reason } => format!(
                "events of this session are not arriving: no follower reads its hook log: {reason}"
            ),
        }
    }
}

/// A backlog being caught up.
#[derive(Debug)]
pub(crate) struct Backlog {
    summary: BacklogSummary,
    /// The last status or activity hook seen, delivered when the backlog ends.
    held: Option<HookLine>,
    /// The waiting hooks no later hook of the backlog has shown the agent moved on from.
    pending_prompts: Vec<HookLine>,
    /// Now, in Unix milliseconds, as a message's lateness is judged.
    now_unix_ms: i64,
}

/// What one line of a backlog does: the hooks to deliver now, in order, and — when the backlog
/// ended with it — its summary.
#[derive(Debug, Default)]
pub(crate) struct BacklogStep {
    pub(crate) deliver: Vec<HookLine>,
    pub(crate) summary: Option<BacklogSummary>,
}

impl Backlog {
    /// The backlog of `log` from byte `from` up to `ends_at`.
    pub(crate) fn new(log: &str, from: u64, ends_at: u64) -> Self {
        Self {
            summary: BacklogSummary {
                log: log.to_string(),
                from,
                to: ends_at,
                lines: 0,
                messages_late: 0,
                statuses_coalesced: 0,
                prompts_expired: 0,
            },
            held: None,
            pending_prompts: Vec::new(),
            now_unix_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    /// The log was found longer while this backlog was being caught up (a stall told again).
    pub(crate) fn extend_to(&mut self, ends_at: u64) {
        self.summary.to = self.summary.to.max(ends_at);
    }

    /// One line, ending at `end_offset`: `hook` when it is one. A line past the backlog's end ends
    /// the backlog first and is delivered as it happened.
    pub(crate) fn line(&mut self, hook: Option<HookLine>, end_offset: u64) -> BacklogStep {
        if end_offset > self.summary.to {
            let mut step = self.finish();
            step.deliver.extend(hook);
            return step;
        }
        self.summary.lines += 1;
        let mut step = BacklogStep::default();
        match hook {
            None => {}
            Some(hook) if hook.event == tddy_core::REMOTE_MESSAGE_EVENT => {
                let (message, late) = marked_late(hook, self.now_unix_ms);
                if late {
                    self.summary.messages_late += 1;
                }
                step.deliver.push(message);
            }
            Some(hook) if hook.answer_nonce.is_some() => self.pending_prompts.push(hook),
            Some(hook) => {
                if !WHILE_WAITING.contains(&hook.event.as_str()) {
                    self.summary.prompts_expired += self.pending_prompts.len() as u64;
                    self.pending_prompts.clear();
                }
                if self.held.replace(hook).is_some() {
                    self.summary.statuses_coalesced += 1;
                }
            }
        }
        if end_offset == self.summary.to {
            let finished = self.finish();
            step.deliver.extend(finished.deliver);
            step.summary = finished.summary;
        }
        step
    }

    fn finish(&mut self) -> BacklogStep {
        let mut deliver: Vec<HookLine> = self.held.take().into_iter().collect();
        deliver.append(&mut self.pending_prompts);
        BacklogStep {
            deliver,
            summary: Some(self.summary.clone()),
        }
    }
}

/// `message` with its text prefixed `[late: sent <UTC time>] ` when the time its `message_id`
/// (`m-<unix ms>-…`, as the target's `tddy-tools send` mints it) carries is more than
/// [`LATE_AFTER`] before `now_unix_ms`, and whether it was. A message whose id carries no time is
/// delivered as it is: nothing says it is late.
fn marked_late(mut message: HookLine, now_unix_ms: i64) -> (HookLine, bool) {
    let sent_ms = message
        .payload
        .get("message_id")
        .and_then(serde_json::Value::as_str)
        .and_then(sent_ms_of);
    let Some(sent_ms) = sent_ms.filter(|sent| now_unix_ms - sent > LATE_AFTER.as_millis() as i64)
    else {
        return (message, false);
    };
    let Some(sent) = chrono::DateTime::from_timestamp_millis(sent_ms) else {
        return (message, false);
    };
    let marker = format!("[late: sent {}] ", sent.format("%Y-%m-%d %H:%M:%S UTC"));
    if let Some(text) = message
        .payload
        .get_mut("text")
        .filter(|text| text.is_string())
    {
        let original = text.as_str().unwrap_or_default().to_string();
        *text = serde_json::Value::String(format!("{marker}{original}"));
    }
    (message, true)
}

/// The Unix milliseconds a target-minted message id carries: `m-<unix ms>-<pid>-<random>`.
fn sent_ms_of(message_id: &str) -> Option<i64> {
    message_id
        .strip_prefix("m-")?
        .split('-')
        .next()?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    /// 2027-01-01 14:27:44 UTC, as the target's shim minted it.
    const SENT_MS: i64 = 1_798_813_664_000;

    fn a_message(message_id: &str) -> HookLine {
        HookLine {
            event: tddy_core::REMOTE_MESSAGE_EVENT.to_string(),
            payload: serde_json::json!({"text": "PR 1701 is green", "message_id": message_id}),
            answer_nonce: None,
        }
    }

    fn a_hook(event: &str, nonce: Option<&str>) -> HookLine {
        HookLine {
            event: event.to_string(),
            payload: serde_json::json!({"hook_event_name": event}),
            answer_nonce: nonce.map(str::to_string),
        }
    }

    fn the_text_of((message, _): (HookLine, bool)) -> String {
        message.payload["text"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn a_message_sent_hours_before_it_is_delivered_is_marked_late_with_its_send_time() {
        let five_hours_later = SENT_MS + 5 * 3_600_000;

        assert_eq!(
            the_text_of(marked_late(
                a_message("m-1798813664000-3344222-544311226"),
                five_hours_later
            )),
            "[late: sent 2027-01-01 14:27:44 UTC] PR 1701 is green"
        );
    }

    #[test]
    fn a_message_sent_seconds_before_it_is_delivered_is_not_marked() {
        assert_eq!(
            the_text_of(marked_late(
                a_message("m-1798813664000-3344222-544311226"),
                SENT_MS + 5_000
            )),
            "PR 1701 is green"
        );
    }

    #[test]
    fn a_message_whose_id_carries_no_time_is_not_marked() {
        assert_eq!(
            the_text_of(marked_late(
                a_message("m-ba4bc554-e631-4e14-9f85-6380bd1809cf"),
                SENT_MS
            )),
            "PR 1701 is green"
        );
    }

    #[test]
    fn a_prompt_still_pending_when_the_backlog_ends_is_raised_after_the_held_status() {
        // Given a new session's backlog: its start, then a permission request its hook waits on,
        // and the notification the agent raises while it waits
        let mut backlog = Backlog::new("/w/.tddy/hooks.log", 0, 300);
        backlog.line(Some(a_hook("SessionStart", None)), 100);
        backlog.line(Some(a_hook("PermissionRequest", Some("n-1"))), 200);

        // When the backlog ends with the notification
        let step = backlog.line(Some(a_hook("Notification", None)), 300);

        // Then the notification stands for the statuses and the prompt is raised
        assert_eq!(
            step.deliver
                .iter()
                .map(|hook| hook.event.as_str())
                .collect::<Vec<_>>(),
            vec!["Notification", "PermissionRequest"]
        );
    }

    #[test]
    fn a_prompt_the_agent_moved_on_from_is_not_raised() {
        // Given a backlog with a permission request the agent moved on from
        let mut backlog = Backlog::new("/w/.tddy/hooks.log", 0, 200);
        backlog.line(Some(a_hook("PermissionRequest", Some("n-1"))), 100);

        // When the backlog ends with the turn's end
        let step = backlog.line(Some(a_hook("Stop", None)), 200);

        // Then only the turn's end is delivered, and the prompt is counted expired
        assert_eq!(
            (
                step.deliver
                    .iter()
                    .map(|hook| hook.event.clone())
                    .collect::<Vec<_>>(),
                step.summary.map(|summary| summary.prompts_expired)
            ),
            (vec!["Stop".to_string()], Some(1))
        );
    }

    #[test]
    fn a_stall_needs_attention_and_a_caught_up_backlog_does_not() {
        let stalled = HookRelayHealth::Stalled {
            log: "/w/.tddy/hooks.log".to_string(),
            at_byte: 102_467_512,
            log_size: 106_301_356,
            reason: "end of stream, exit status 255".to_string(),
        };
        let caught_up = HookRelayHealth::CaughtUp(Backlog::new("/w/.tddy/hooks.log", 0, 1).summary);

        assert_eq!(
            (stalled.needs_attention(), caught_up.needs_attention()),
            (true, false)
        );
    }
}
