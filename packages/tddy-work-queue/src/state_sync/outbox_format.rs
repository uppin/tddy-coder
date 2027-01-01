//! The outbox file's text form (`#queue-truth` 4/12): one line per fact, tab-separated, with a tab,
//! newline or backslash in a field escaped — so the file is readable and needs no serializer.
//!
//! ```text
//! queue-sync-outbox v1
//! next_sequence<TAB>5
//! batch<TAB>queue host<TAB>origin<TAB>sequence<TAB>source<TAB>queue owner<TAB>item
//! write<TAB>key<TAB>tone<TAB>text      (sets the signal)
//! clear<TAB>key                        (clears it)
//! ```
//!
//! A `write` or `clear` line belongs to the `batch` line above it. A file that does not read back is
//! an error, never an empty outbox: what it held is what the operator would lose.

use tddy_changeset_api::api::changeset::BadgeTone;
use tddy_work_queue_rules::item_signals::{SignalValue, SignalWrite};

use super::outbox::PendingBatch;
use crate::api::state_sync::{RemoteItemSignals, SessionItemRef, StateSyncError};

const HEADER: &str = "queue-sync-outbox v1";

/// What the outbox file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OutboxState {
    /// The sequence the next batch gets; never goes back, so a restart never reuses one.
    pub next_sequence: u64,
    pub pending: Vec<PendingBatch>,
}

impl Default for OutboxState {
    fn default() -> Self {
        Self {
            next_sequence: 1,
            pending: Vec::new(),
        }
    }
}

pub(super) fn render(state: &OutboxState) -> String {
    let mut out = format!("{HEADER}\nnext_sequence\t{}\n", state.next_sequence);
    for waiting in &state.pending {
        let batch = &waiting.batch;
        out.push_str(&line(&[
            "batch",
            &waiting.queue_daemon_instance_id,
            &batch.origin_daemon_instance_id,
            &batch.sequence.to_string(),
            &batch.source,
            &batch.item.queue_owner_session_id,
            &batch.item.item_id,
        ]));
        for write in &batch.writes {
            out.push_str(&match &write.value {
                Some(value) => line(&["write", &write.key, tone_name(value.tone), &value.text]),
                None => line(&["clear", &write.key]),
            });
        }
    }
    out
}

pub(super) fn parse(text: &str) -> Result<OutboxState, StateSyncError> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, HEADER)) => {}
        _ => return Err(corrupt(1, "not an outbox file")),
    }
    let mut state = OutboxState::default();
    for (index, raw) in lines {
        let number = index + 1;
        let fields: Vec<String> = raw.split('\t').map(unescape).collect();
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        match fields.as_slice() {
            ["next_sequence", sequence] => {
                state.next_sequence = number_field(sequence, number)?;
            }
            ["batch", host, origin, sequence, source, owner, item] => {
                state.pending.push(PendingBatch {
                    queue_daemon_instance_id: host.to_string(),
                    batch: RemoteItemSignals {
                        item: SessionItemRef {
                            queue_owner_session_id: owner.to_string(),
                            item_id: item.to_string(),
                        },
                        writes: Vec::new(),
                        source: source.to_string(),
                        origin_daemon_instance_id: origin.to_string(),
                        sequence: number_field(sequence, number)?,
                    },
                });
            }
            ["write", key, tone, text] => {
                let value = SignalValue {
                    text: text.to_string(),
                    tone: tone_from(tone).ok_or_else(|| corrupt(number, "unknown tone"))?,
                };
                push_write(&mut state, key, Some(value), number)?;
            }
            ["clear", key] => push_write(&mut state, key, None, number)?,
            _ => return Err(corrupt(number, "unrecognised line")),
        }
    }
    Ok(state)
}

fn push_write(
    state: &mut OutboxState,
    key: &str,
    value: Option<SignalValue>,
    number: usize,
) -> Result<(), StateSyncError> {
    let waiting = state
        .pending
        .last_mut()
        .ok_or_else(|| corrupt(number, "a signal line before any batch line"))?;
    waiting.batch.writes.push(SignalWrite {
        key: key.to_string(),
        value,
    });
    Ok(())
}

fn number_field(field: &str, number: usize) -> Result<u64, StateSyncError> {
    field
        .parse()
        .map_err(|_| corrupt(number, "a number was expected"))
}

fn corrupt(line: usize, why: &str) -> StateSyncError {
    StateSyncError::Store(format!(
        "the sync outbox is unreadable at line {line}: {why}"
    ))
}

fn tone_name(tone: BadgeTone) -> &'static str {
    match tone {
        BadgeTone::Info => "info",
        BadgeTone::Success => "success",
        BadgeTone::Warning => "warning",
        BadgeTone::Danger => "danger",
    }
}

fn tone_from(name: &str) -> Option<BadgeTone> {
    [
        BadgeTone::Info,
        BadgeTone::Success,
        BadgeTone::Warning,
        BadgeTone::Danger,
    ]
    .into_iter()
    .find(|tone| tone_name(*tone) == name)
}

fn line(fields: &[&str]) -> String {
    let escaped: Vec<String> = fields.iter().map(|field| escape(field)).collect();
    format!("{}\n", escaped.join("\t"))
}

fn escape(field: &str) -> String {
    let mut out = String::with_capacity(field.len());
    for c in field.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(field: &str) -> String {
    let mut out = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
