//! The daemon-owned, write-ahead audit trail of the app debug tools.
//!
//! One JSONL file, `<dir>/app-debug.jsonl` (`<dir>` mode `0700`), written by its own writer because
//! a failed write must be detectable — the `log` crate swallows failures. Every call writes a
//! `requested` record **before** dispatch and is refused when that write fails; its outcome follows
//! under the same `audit_id`. Retention is the daemon's regular log retention (decision D9): the
//! file is rotated at startup to `app-debug.<ISO-8601>.jsonl`, keeping `max_rotated` earlier files.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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

impl AuditRecord {
    /// A record skeleton: who, when, under which id — the caller fills in the details.
    #[must_use]
    pub fn base(audit_id: String, phase: AuditOutcome, principal: &str, login: &str) -> Self {
        Self {
            audit_id,
            at_unix_ms: unix_ms_now(),
            phase,
            session_id: String::new(),
            project_id: String::new(),
            git_url: String::new(),
            principal: principal.to_string(),
            login: login.to_string(),
            tool: String::new(),
            window_id: String::new(),
            target: String::new(),
            args_json: String::new(),
            args_sha256: String::new(),
            result_bytes: 0,
            result_sha256: String::new(),
            reason: String::new(),
        }
    }
}

/// Wall-clock milliseconds since the epoch; saturates at 0 before the epoch.
#[must_use]
pub(crate) fn unix_ms_now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// The audit trail of one daemon.
#[derive(Clone)]
pub struct AuditLog {
    dir: PathBuf,
    /// Serialises concurrent appends, shared by every clone of the handle.
    writes: Arc<Mutex<()>>,
}

impl AuditLog {
    /// The trail under `dir`. Nothing is created until the first write.
    #[must_use]
    pub fn at(dir: PathBuf) -> Self {
        Self {
            dir,
            writes: Arc::new(Mutex::new(())),
        }
    }

    /// Rotate the current file aside, as the daemon's own logs are at startup, keeping
    /// `max_rotated` earlier files (`0` keeps the file and rotates nothing).
    pub fn rotate_at_startup(&self, max_rotated: usize) -> std::io::Result<()> {
        if max_rotated == 0 {
            return Ok(());
        }
        let current = self.dir.join(AUDIT_FILE_NAME);
        if !current.exists() {
            return Ok(());
        }
        let rotated = self.dir.join(format!(
            "app-debug.{}.jsonl",
            iso_8601_timestamp(SystemTime::now())
        ));
        std::fs::rename(&current, &rotated)?;
        // Keep only the `max_rotated` newest rotations, lexicographic order being chronological
        // for this timestamp shape.
        let mut rotations: Vec<PathBuf> = std::fs::read_dir(&self.dir)?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let name = path.file_name()?.to_str()?;
                (name.starts_with("app-debug.")
                    && name.ends_with(".jsonl")
                    && name != AUDIT_FILE_NAME)
                    .then_some(path)
            })
            .collect();
        rotations.sort();
        let excess = rotations.len().saturating_sub(max_rotated);
        for path in rotations.into_iter().take(excess) {
            std::fs::remove_file(&path)?;
        }
        Ok(())
    }

    /// Append `record`, durably. A failure is a refusal (`unavailable`) the caller must honour.
    pub fn append(&self, record: &AuditRecord) -> Result<(), Refusal> {
        let _guard = self
            .writes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let refusal = |e: String| {
            Refusal::new(
                crate::RefusalCode::Unavailable,
                format!(
                    "the app debug audit trail at {} could not be written: {e}",
                    self.dir.display()
                ),
            )
        };
        if let Err(e) = std::fs::create_dir_all(&self.dir) {
            return Err(refusal(e.to_string()));
        }
        #[cfg(unix)]
        if let Err(e) = std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700))
        {
            return Err(refusal(e.to_string()));
        }
        let line = match serde_json::to_string(record) {
            Ok(line) => line,
            Err(e) => return Err(refusal(e.to_string())),
        };
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.dir.join(AUDIT_FILE_NAME))?;
            file.write_all(line.as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_data()
        };
        match write() {
            Ok(()) => Ok(()),
            Err(e) => Err(refusal(e.to_string())),
        }
    }

    /// The current file's records, newest first, at most `limit`.
    pub fn latest(&self, limit: usize) -> std::io::Result<Vec<AuditRecord>> {
        let contents = match std::fs::read_to_string(self.dir.join(AUDIT_FILE_NAME)) {
            Ok(contents) => contents,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut records = Vec::new();
        for line in contents.lines() {
            if line.is_empty() {
                continue;
            }
            records.push(serde_json::from_str(line).map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("the audit trail holds an unreadable record: {e}"),
                )
            })?);
        }
        records.reverse();
        records.truncate(limit);
        Ok(records)
    }
}

/// A fresh audit id: the wall-clock time plus a process-wide counter, so ids are unique within a
/// daemon run and roughly ordered.
#[must_use]
pub fn mint_audit_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!(
        "audit-{}-{:04}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// The SHA-256 of `data`, hex-encoded — the digest an audit record stores beside a payload.
#[must_use]
pub fn sha256_hex(data: &str) -> String {
    let digest = Sha256::digest(data.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// `2026-12-06T16-04-00Z` — an ISO-8601 instant whose colons are dashes, so it is a legal file
/// name and lexicographic order is chronological.
fn iso_8601_timestamp(at: SystemTime) -> String {
    let secs = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    let (hour, minute, second) = ((secs % 86_400) / 3_600, (secs % 3_600) / 60, secs % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}-{minute:02}-{second:02}Z")
}

/// The civil (Gregorian) date of day `z` days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}
