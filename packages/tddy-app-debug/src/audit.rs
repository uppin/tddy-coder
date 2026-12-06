//! The daemon-owned, write-ahead audit trail of the app debug tools.
//!
//! One JSONL file, `<dir>/app-debug.jsonl` (`<dir>` mode `0700`), written by its own writer because
//! a failed write must be detectable — the `log` crate swallows failures. Every call writes a
//! `requested` record **before** dispatch and is refused when that write fails; its outcome follows
//! under the same `audit_id`. Retention is the daemon's regular log retention (decision D9): the
//! file is rotated at startup to `app-debug.<ISO-8601>.jsonl`, keeping `max_rotated` earlier files.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::refusal::Refusal;

/// The file every record is appended to, inside the audit directory.
pub const AUDIT_FILE_NAME: &str = "app-debug.jsonl";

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

/// One line of the audit file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub audit_id: String,
    pub at_unix_ms: i64,
    pub phase: AuditOutcome,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub git_url: String,
    /// `agent` or `user`.
    pub principal: String,
    pub login: String,
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub window_id: String,
    #[serde(default)]
    pub target: String,
    /// The call's arguments as JSON (for eval, the full script).
    #[serde(default)]
    pub args_json: String,
    #[serde(default)]
    pub args_sha256: String,
    #[serde(default)]
    pub result_bytes: u64,
    #[serde(default)]
    pub result_sha256: String,
    /// Why the call was refused; empty otherwise.
    #[serde(default)]
    pub reason: String,
}

/// The audit trail of one daemon.
#[derive(Clone)]
pub struct AuditLog {
    dir: PathBuf,
}

impl AuditLog {
    /// The trail under `dir`. Nothing is created until the first write.
    #[must_use]
    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Rotate the current file aside, as the daemon's own logs are at startup, keeping
    /// `max_rotated` earlier files (`0` keeps the file and rotates nothing).
    pub fn rotate_at_startup(&self, max_rotated: usize) -> std::io::Result<()> {
        let _ = (&self.dir, max_rotated);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AuditLog::rotate_at_startup")
    }

    /// Append `record`, durably. A failure is a refusal (`unavailable`) the caller must honour.
    pub fn append(&self, record: &AuditRecord) -> Result<(), Refusal> {
        let _ = record;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AuditLog::append")
    }

    /// The current file's records, newest first, at most `limit`.
    pub fn latest(&self, limit: usize) -> std::io::Result<Vec<AuditRecord>> {
        let _ = limit;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AuditLog::latest")
    }
}
