//! How a call ended, as the audit trail records it.

use serde::{Deserialize, Serialize};

/// How a call or settings change ended, or that it was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    Requested,
    Completed,
    Refused,
    Denied,
    TimedOut,
    Failed,
    /// The master switch changed.
    Toggle,
    /// The URL list changed.
    UrlList,
    Grant,
    Revoke,
}

impl AuditOutcome {
    /// The outcome as the wire and the log spell it (the serde spelling).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Completed => "completed",
            Self::Refused => "refused",
            Self::Denied => "denied",
            Self::TimedOut => "timed_out",
            Self::Failed => "failed",
            Self::Toggle => "toggle",
            Self::UrlList => "url_list",
            Self::Grant => "grant",
            Self::Revoke => "revoke",
        }
    }
}
