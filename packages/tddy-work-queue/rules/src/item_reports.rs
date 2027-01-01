//! A session's report on its own item (`#queue-truth` 11/12): a status line, a note for the change
//! log, and toned badges — each a `report.*` signal the queue keeps.

use tddy_changeset_format::changeset::BadgeTone;

use crate::item_signals::SignalWrite;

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

/// Why a report was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportRefusal {
    Empty,
    BadBadgeKey(String),
}

/// The signal writes a report makes; a report with nothing in it is refused.
pub fn report_writes(report: &ItemReport) -> Result<Vec<SignalWrite>, ReportRefusal> {
    // TODO(session-reports): implement
    let _ = report;
    Err(ReportRefusal::Empty)
}
