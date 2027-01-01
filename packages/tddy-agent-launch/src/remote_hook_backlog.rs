//! Catching up a target session's hook log that nobody read for a while, and the health of that
//! relay as the daemon tells it.
//!
//! When a follower (re)starts — a restarted daemon, a re-attach, a stalled follower receiving again
//! — the bytes already in the log were written while nobody read them: hours of them, at worst
//! (2027-01-01: 80 messages and about 100 turn ends and notifications). Delivered as if new, they
//! would read as a fresh wave of turn-finished events and permission prompts. So a backlog is
//! caught up, not replayed:
//!
//! - a **message** (`tddy-tools send`, [`tddy_core::REMOTE_MESSAGE_EVENT`]) is delivered, its text
//!   prefixed `[late: sent <UTC time>] ` from the time its id carries — a message is never lost;
//! - a **waiting hook** (a permission request) is not raised: its hook stopped waiting for an answer
//!   long ago, and the agent asked in its own terminal;
//! - every **other hook** (status and activity) is folded into the last one, which is delivered
//!   once the backlog ends, so the session's state is current with no wave of old transitions;
//! - one [`HookRelayHealth::CaughtUp`] summary says what was done.

use crate::remote_hook_follower::HookLine;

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
    /// The messages delivered, each marked late.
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
                format!("events of this session arrive again from byte {at_byte} of its hook log {log}")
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
                self.summary.messages_late += 1;
                step.deliver.push(marked_late(hook));
            }
            Some(hook) if hook.answer_nonce.is_some() => self.summary.prompts_expired += 1,
            Some(hook) => {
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
        BacklogStep {
            deliver: self.held.take().into_iter().collect(),
            summary: Some(self.summary.clone()),
        }
    }
}

/// `message` with its text prefixed `[late: sent <UTC time>] `, the time its `message_id`
/// (`m-<unix ms>-…`, as the target's `tddy-tools send` mints it) carries; `[late] ` when it
/// carries none.
fn marked_late(mut message: HookLine) -> HookLine {
    let sent = message
        .payload
        .get("message_id")
        .and_then(serde_json::Value::as_str)
        .and_then(sent_at_of);
    let marker = match sent {
        Some(sent) => format!("[late: sent {sent}] "),
        None => "[late] ".to_string(),
    };
    if let Some(text) = message
        .payload
        .get_mut("text")
        .filter(|text| text.is_string())
    {
        let original = text.as_str().unwrap_or_default().to_string();
        *text = serde_json::Value::String(format!("{marker}{original}"));
    }
    message
}

/// The UTC time a target-minted message id carries: `m-<unix ms>-<pid>-<random>`.
fn sent_at_of(message_id: &str) -> Option<String> {
    let millis: i64 = message_id.strip_prefix("m-")?.split('-').next()?.parse().ok()?;
    let sent = chrono::DateTime::from_timestamp_millis(millis)?;
    Some(sent.format("%Y-%m-%d %H:%M:%S UTC").to_string())
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn a_target_minted_message_id_names_when_it_was_sent() {
        assert_eq!(
            sent_at_of("m-1798813664000-3344222-544311226"),
            Some("2027-01-01 14:27:44 UTC".to_string())
        );
    }

    #[test]
    fn a_message_id_minted_by_a_daemon_names_no_time() {
        assert_eq!(sent_at_of("m-ba4bc554-e631-4e14-9f85-6380bd1809cf"), None);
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
