//! A task's line log: stdout / stderr / info lines with absolute offsets, bounded by a byte budget,
//! optionally persisted through the `tddy-fs` port, readable by offset or tail, greppable, and
//! followable live.
//!
//! Offsets count lines from the first line the log ever held: dropping the oldest lines past the
//! cap advances `first_offset` and never renumbers a line.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::broadcast;

/// The default byte budget of a log (8 MiB of line text).
pub const DEFAULT_LOG_CAP_BYTES: usize = 8 * 1024 * 1024;

/// The most lines one `read` answers.
pub const MAX_READ_LINES: usize = 2_000;

/// The most matches one `grep` answers.
pub const MAX_GREP_MATCHES: u32 = 500;

/// The most context lines on each side of a grep match.
pub const MAX_GREP_CONTEXT: u32 = 20;

/// The stream a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
    /// A line the task body wrote about its own progress.
    Info,
}

/// One line of a task's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub offset: u64,
    pub unix_ms: u64,
    pub stream: LogStream,
    pub text: String,
}

/// A window of a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogPage {
    pub lines: Vec<LogLine>,
    /// The offset of the oldest line the log still holds.
    pub first_offset: u64,
    /// The offset the next appended line will get — where a follower resumes.
    pub next_offset: u64,
    /// Whether lines before the requested offset were already dropped past the cap.
    pub truncated_before: bool,
}

/// What a grep looks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepQuery {
    /// A regular expression (`regex` syntax).
    pub pattern: String,
    pub case_insensitive: bool,
    /// Lines of context on each side, capped at [`MAX_GREP_CONTEXT`].
    pub context_lines: u32,
    /// Matches answered at most, capped at [`MAX_GREP_MATCHES`].
    pub max_matches: u32,
}

/// One grep match with its context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepMatch {
    pub line: LogLine,
    pub before: Vec<LogLine>,
    pub after: Vec<LogLine>,
}

/// A grep's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepResult {
    pub matches: Vec<GrepMatch>,
    /// Whether more lines matched than `max_matches`.
    pub truncated: bool,
}

/// Why a log operation failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TaskLogError {
    #[error("invalid pattern: {0}")]
    InvalidPattern(String),
    #[error("task log i/o: {0}")]
    Io(String),
}

/// A task's line log.
#[derive(Debug)]
pub struct TaskLog {
    cap_bytes: usize,
    file: Option<(Arc<dyn tddy_fs::Fs>, PathBuf)>,
}

impl TaskLog {
    /// A log held in memory only.
    pub fn in_memory(cap_bytes: usize) -> Self {
        Self {
            cap_bytes,
            file: None,
        }
    }

    /// A log mirrored to `path` (one JSON line per log line); an existing file is loaded.
    pub fn persisted(
        fs: Arc<dyn tddy_fs::Fs>,
        path: PathBuf,
        cap_bytes: usize,
    ) -> Result<Self, TaskLogError> {
        let _ = (&fs, &path, cap_bytes);
        todo!("TODO(task-log): implement")
    }

    /// The byte budget this log keeps.
    pub fn cap_bytes(&self) -> usize {
        self.cap_bytes
    }

    /// Append one line; returns its offset.
    pub fn append(&self, stream: LogStream, text: &str) -> u64 {
        let _ = (stream, text, &self.file);
        todo!("TODO(task-log): implement")
    }

    /// Up to `limit` lines from `from_offset` (clamped to the oldest line held).
    pub fn read(&self, from_offset: u64, limit: usize) -> LogPage {
        let _ = (from_offset, limit);
        todo!("TODO(task-log): implement")
    }

    /// The last `lines` lines.
    pub fn tail(&self, lines: usize) -> LogPage {
        let _ = lines;
        todo!("TODO(task-log): implement")
    }

    /// The lines matching `query`, oldest first, with context.
    pub fn grep(&self, query: &GrepQuery) -> Result<GrepResult, TaskLogError> {
        let _ = query;
        todo!("TODO(task-log): implement")
    }

    /// Every line appended from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<LogLine> {
        todo!("TODO(task-log): implement")
    }

    /// The offset the next appended line will get.
    pub fn next_offset(&self) -> u64 {
        todo!("TODO(task-log): implement")
    }
}
