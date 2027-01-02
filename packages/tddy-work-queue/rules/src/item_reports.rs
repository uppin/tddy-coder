//! A session's report on its own item (`#queue-truth` 11/12): a status line, a note for the change
//! log, and toned badges — each a `report.*` signal the queue keeps.

use tddy_changeset_format::changeset::BadgeTone;

use crate::item_signals::{SignalValue, SignalWrite, MAX_SIGNAL_TEXT_CHARS};

pub const REPORT_STATUS_KEY: &str = "report.status";
pub const REPORT_NOTE_KEY: &str = "report.note";
/// A badge's key is `report.badge.<key>`.
pub const REPORT_BADGE_PREFIX: &str = "report.badge.";

/// One report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemReport {
    pub status: Option<String>,
    pub note: Option<String>,
    pub badges: Vec<ReportBadge>,
}

/// A badge a report sets; an empty `text` clears it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportBadge {
    pub key: String,
    pub text: String,
    pub tone: BadgeTone,
}

/// The longest badge key a report may set.
pub const MAX_BADGE_KEY_CHARS: usize = 32;

/// Why a report was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportRefusal {
    /// Nothing to report: no status, no note, no badge.
    Empty,
    /// A badge key that is empty, too long, or holds a character outside `a-z A-Z 0-9 - _`.
    BadBadgeKey(String),
    /// A status, note or badge text longer than [`MAX_SIGNAL_TEXT_CHARS`] — refused here, because a
    /// queue's door would refuse it too, and a batch the door refuses would wait in the outbox for ever.
    TooLong { key: String, chars: usize },
}

impl std::fmt::Display for ReportRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "a report needs a status, a note or a badge"),
            Self::BadBadgeKey(key) => write!(
                f,
                "badge key {key:?}: use 1 to {MAX_BADGE_KEY_CHARS} letters, digits, '-' or '_'"
            ),
            Self::TooLong { key, chars } => write!(
                f,
                "{key}: {chars} characters, at most {MAX_SIGNAL_TEXT_CHARS}"
            ),
        }
    }
}

/// The signal writes a report makes; a report with nothing in it is refused. A status and a note
/// are `Info`; a badge is set in its tone, or cleared when its text is empty.
pub fn report_writes(report: &ItemReport) -> Result<Vec<SignalWrite>, ReportRefusal> {
    let mut writes = Vec::new();
    for (key, text) in [
        (REPORT_STATUS_KEY, report.status.as_deref()),
        (REPORT_NOTE_KEY, report.note.as_deref()),
    ] {
        if let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) {
            writes.push(set(key, text, BadgeTone::Info)?);
        }
    }
    for badge in &report.badges {
        if !valid_badge_key(&badge.key) {
            return Err(ReportRefusal::BadBadgeKey(badge.key.clone()));
        }
        let key = format!("{REPORT_BADGE_PREFIX}{}", badge.key);
        let text = badge.text.trim();
        writes.push(if text.is_empty() {
            SignalWrite { key, value: None }
        } else {
            set(&key, text, badge.tone)?
        });
    }
    if writes.is_empty() {
        return Err(ReportRefusal::Empty);
    }
    Ok(writes)
}

fn set(key: &str, text: &str, tone: BadgeTone) -> Result<SignalWrite, ReportRefusal> {
    let chars = text.chars().count();
    if chars > MAX_SIGNAL_TEXT_CHARS {
        return Err(ReportRefusal::TooLong {
            key: key.to_string(),
            chars,
        });
    }
    Ok(SignalWrite {
        key: key.to_string(),
        value: Some(SignalValue {
            text: text.to_string(),
            tone,
        }),
    })
}

fn valid_badge_key(key: &str) -> bool {
    !key.is_empty()
        && key.chars().count() <= MAX_BADGE_KEY_CHARS
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(text: &str) -> ItemReport {
        ItemReport {
            status: Some(text.to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn a_report_with_nothing_in_it_is_refused() {
        assert_eq!(
            report_writes(&ItemReport::default()),
            Err(ReportRefusal::Empty)
        );
        assert_eq!(report_writes(&status("   ")), Err(ReportRefusal::Empty));
    }

    #[test]
    fn status_note_and_badge_each_become_a_signal() {
        let report = ItemReport {
            status: Some("green".to_string()),
            note: Some("tests pass".to_string()),
            badges: vec![ReportBadge {
                key: "phase".to_string(),
                text: "green".to_string(),
                tone: BadgeTone::Success,
            }],
        };

        let keys: Vec<_> = report_writes(&report)
            .unwrap()
            .into_iter()
            .map(|w| (w.key, w.value.map(|v| (v.text, v.tone))))
            .collect();

        assert_eq!(
            keys,
            vec![
                (
                    "report.status".to_string(),
                    Some(("green".to_string(), BadgeTone::Info))
                ),
                (
                    "report.note".to_string(),
                    Some(("tests pass".to_string(), BadgeTone::Info))
                ),
                (
                    "report.badge.phase".to_string(),
                    Some(("green".to_string(), BadgeTone::Success))
                ),
            ]
        );
    }

    #[test]
    fn a_badge_with_empty_text_clears_it() {
        let report = ItemReport {
            badges: vec![ReportBadge {
                key: "phase".to_string(),
                text: String::new(),
                tone: BadgeTone::Info,
            }],
            ..Default::default()
        };

        assert_eq!(
            report_writes(&report).unwrap(),
            vec![SignalWrite {
                key: "report.badge.phase".to_string(),
                value: None
            }]
        );
    }

    #[test]
    fn a_badge_key_outside_the_allowed_characters_is_refused() {
        let report = ItemReport {
            badges: vec![ReportBadge {
                key: "a b".to_string(),
                text: "x".to_string(),
                tone: BadgeTone::Info,
            }],
            ..Default::default()
        };

        assert_eq!(
            report_writes(&report),
            Err(ReportRefusal::BadBadgeKey("a b".to_string()))
        );
    }

    #[test]
    fn a_text_longer_than_a_signal_may_hold_is_refused_before_it_is_sent() {
        assert_eq!(
            report_writes(&status(&"x".repeat(MAX_SIGNAL_TEXT_CHARS + 1))),
            Err(ReportRefusal::TooLong {
                key: "report.status".to_string(),
                chars: MAX_SIGNAL_TEXT_CHARS + 1
            })
        );
    }
}
