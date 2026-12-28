//! A task's line log: stdout / stderr / info lines with absolute offsets, bounded by a byte budget,
//! optionally persisted through the `tddy-fs` port, readable by offset or tail, greppable, and
//! followable live.
//!
//! Offsets count lines from the first line the log ever held: dropping the oldest lines past the
//! cap advances `first_offset` and never renumbers a line.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::broadcast;

use crate::json_wire::{self, Json};

/// The default byte budget of a log (8 MiB of line text).
pub const DEFAULT_LOG_CAP_BYTES: usize = 8 * 1024 * 1024;

/// The most lines one `read` answers.
pub const MAX_READ_LINES: usize = 2_000;

/// The most matches one `grep` answers.
pub const MAX_GREP_MATCHES: u32 = 500;

/// The most context lines on each side of a grep match.
pub const MAX_GREP_CONTEXT: u32 = 20;

/// How many lines a live follower may fall behind before the broadcast drops some.
const LOG_BROADCAST_CAPACITY: usize = 512;

/// The stream a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
    /// A line the task body wrote about its own progress.
    Info,
}

impl LogStream {
    fn as_json(&self) -> &'static str {
        match self {
            LogStream::Stdout => "stdout",
            LogStream::Stderr => "stderr",
            LogStream::Info => "info",
        }
    }

    fn from_json(name: &str) -> Option<Self> {
        match name {
            "stdout" => Some(LogStream::Stdout),
            "stderr" => Some(LogStream::Stderr),
            "info" => Some(LogStream::Info),
            _ => None,
        }
    }
}

/// What a log line reports, for a reader that should not parse its text: a kind (e.g.
/// `start.step`) and string attributes. A line without one is plain output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogTag {
    pub kind: String,
    pub attributes: BTreeMap<String, String>,
}

/// One line of a task's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub offset: u64,
    pub unix_ms: u64,
    pub stream: LogStream,
    pub text: String,
    pub tag: Option<LogTag>,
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

/// The mutable side of a log, guarded by the [`TaskLog`]'s mutex.
#[derive(Debug)]
struct State {
    lines: VecDeque<LogLine>,
    /// The summed length of the held lines' text — what the byte budget bounds.
    bytes: usize,
    next_offset: u64,
    tx: broadcast::Sender<LogLine>,
}

impl State {
    /// The offset of the oldest line held — or, with none held, where the next line would go.
    fn first_offset(&self) -> u64 {
        self.lines
            .front()
            .map(|line| line.offset)
            .unwrap_or(self.next_offset)
    }

    /// Drop the oldest lines until the held text fits the budget. One line is always kept, even
    /// one that alone exceeds the budget — dropping everything would make a log unreadable.
    fn enforce_cap(&mut self, cap_bytes: usize) {
        while self.bytes > cap_bytes && self.lines.len() > 1 {
            let dropped = self
                .lines
                .pop_front()
                .expect("the log holds a line to drop");
            self.bytes -= dropped.text.len();
        }
    }
}

/// A task's line log.
#[derive(Debug)]
pub struct TaskLog {
    cap_bytes: usize,
    file: Option<(Arc<dyn tddy_fs_contract::Fs>, PathBuf)>,
    state: std::sync::Mutex<State>,
}

impl TaskLog {
    /// A log held in memory only.
    pub fn in_memory(cap_bytes: usize) -> Self {
        Self {
            cap_bytes,
            file: None,
            state: std::sync::Mutex::new(Self::empty_state()),
        }
    }

    /// A log mirrored to `path` (one JSON line per log line); an existing file is loaded.
    pub fn persisted(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        path: PathBuf,
        cap_bytes: usize,
    ) -> Result<Self, TaskLogError> {
        let mut state = Self::empty_state();
        if fs.exists(&path) {
            let contents = fs
                .read_to_string(&path)
                .map_err(|error| TaskLogError::Io(format!("{}: {error}", path.display())))?;
            for encoded in contents.lines() {
                if encoded.is_empty() {
                    continue;
                }
                let line = decode_log_line(encoded)
                    .map_err(|error| TaskLogError::Io(format!("{}: {error}", path.display())))?;
                state.bytes += line.text.len();
                state.next_offset = line.offset + 1;
                state.lines.push_back(line);
            }
            state.enforce_cap(cap_bytes);
        } else if let Some(parent) = path.parent() {
            // `Fs::append` does not create parents, and every later append goes through it.
            fs.create_dir_all(parent)
                .map_err(|error| TaskLogError::Io(format!("{}: {error}", parent.display())))?;
        }
        Ok(Self {
            cap_bytes,
            file: Some((fs, path)),
            state: std::sync::Mutex::new(state),
        })
    }

    fn empty_state() -> State {
        let (tx, _) = broadcast::channel(LOG_BROADCAST_CAPACITY);
        State {
            lines: VecDeque::new(),
            bytes: 0,
            next_offset: 0,
            tx,
        }
    }

    /// The byte budget this log keeps.
    pub fn cap_bytes(&self) -> usize {
        self.cap_bytes
    }

    /// Append one line tagged with what it reports; returns its offset.
    pub fn append_tagged(&self, stream: LogStream, text: &str, tag: LogTag) -> u64 {
        self.append_line(stream, text, Some(tag))
    }

    /// Append one line; returns its offset.
    pub fn append(&self, stream: LogStream, text: &str) -> u64 {
        self.append_line(stream, text, None)
    }

    fn append_line(&self, stream: LogStream, text: &str, tag: Option<LogTag>) -> u64 {
        let unix_ms = now_unix_ms();
        let mut state = self.state.lock().unwrap();
        let offset = state.next_offset;
        state.next_offset += 1;
        state.bytes += text.len();
        let line = LogLine {
            offset,
            unix_ms,
            stream,
            text: text.to_string(),
            tag,
        };
        state.lines.push_back(line.clone());
        state.enforce_cap(self.cap_bytes);
        let _ = state.tx.send(line.clone());
        drop(state);
        if let Some((fs, path)) = &self.file {
            // One JSON object per line, mirrored in the appending task's context.
            if let Err(error) = fs.append(path, encode_log_line(&line).as_bytes()) {
                log::warn!(
                    target: "tddy_task::task_log",
                    "log line {offset} not persisted to {}: {error}",
                    path.display()
                );
            }
        }
        offset
    }

    /// Up to `limit` lines from `from_offset` (clamped to the oldest line held).
    pub fn read(&self, from_offset: u64, limit: usize) -> LogPage {
        let limit = limit.min(MAX_READ_LINES);
        let state = self.state.lock().unwrap();
        let first_offset = state.first_offset();
        let start = from_offset.max(first_offset);
        let lines: Vec<LogLine> = state
            .lines
            .iter()
            .skip_while(|line| line.offset < start)
            .take(limit)
            .cloned()
            .collect();
        LogPage {
            lines,
            first_offset,
            next_offset: state.next_offset,
            truncated_before: from_offset < first_offset,
        }
    }

    /// The last `lines` lines.
    pub fn tail(&self, lines: usize) -> LogPage {
        let next = self.next_offset();
        self.read(next.saturating_sub(lines as u64), lines)
    }

    /// The lines matching `query`, oldest first, with context.
    pub fn grep(&self, query: &GrepQuery) -> Result<GrepResult, TaskLogError> {
        let regex = regex::RegexBuilder::new(&query.pattern)
            .case_insensitive(query.case_insensitive)
            .build()
            .map_err(|error| TaskLogError::InvalidPattern(error.to_string()))?;
        let context = query.context_lines.min(MAX_GREP_CONTEXT) as usize;
        let max_matches = query.max_matches.min(MAX_GREP_MATCHES) as usize;
        let state = self.state.lock().unwrap();
        let held: Vec<LogLine> = state.lines.iter().cloned().collect();
        drop(state);

        let mut matches = Vec::new();
        let mut truncated = false;
        for (index, line) in held.iter().enumerate() {
            if !regex.is_match(&line.text) {
                continue;
            }
            if matches.len() >= max_matches {
                truncated = true;
                break;
            }
            let before = held[index.saturating_sub(context)..index].to_vec();
            let after = held[index + 1..(index + 1 + context).min(held.len())].to_vec();
            matches.push(GrepMatch {
                line: line.clone(),
                before,
                after,
            });
        }
        Ok(GrepResult { matches, truncated })
    }

    /// Every line appended from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<LogLine> {
        self.state.lock().unwrap().tx.subscribe()
    }

    /// The offset the next appended line will get.
    pub fn next_offset(&self) -> u64 {
        self.state.lock().unwrap().next_offset
    }
}

/// Unix milliseconds since the epoch, 0 if the clock is behind it — what a log line and a
/// task's finish time are stamped with.
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// One log line as one JSON object, newline-terminated. A tagged line carries its tag; an
/// untagged one writes no `tag` field, so a log written before tags existed and one written now
/// differ only where a line actually reports something.
fn encode_log_line(line: &LogLine) -> String {
    let tag = match &line.tag {
        Some(tag) => format!(
            ",\"tag\":{{\"kind\":{},\"attributes\":{}}}",
            json_wire::quoted(&tag.kind),
            json_wire::object_from_map(&tag.attributes),
        ),
        None => String::new(),
    };
    format!(
        "{{\"offset\":{},\"unix_ms\":{},\"stream\":{},\"text\":{}{}}}\n",
        line.offset,
        line.unix_ms,
        json_wire::quoted(line.stream.as_json()),
        json_wire::quoted(&line.text),
        tag,
    )
}

/// A line's tag as written by [`encode_log_line`]; `None` when the line carries none — which is
/// every line of a log written before tags existed.
fn decode_tag(value: &Json) -> Option<LogTag> {
    let tag = value.get("tag")?;
    let kind = tag.get("kind").and_then(Json::as_str)?.to_string();
    let mut attributes = BTreeMap::new();
    if let Some(Json::Obj(fields)) = tag.get("attributes") {
        for (key, value) in fields {
            if let Json::Str(text) = value {
                attributes.insert(key.clone(), text.clone());
            }
        }
    }
    Some(LogTag { kind, attributes })
}

fn decode_log_line(encoded: &str) -> Result<LogLine, String> {
    let value = json_wire::parse(encoded)?;
    let offset = value
        .get("offset")
        .and_then(Json::as_i64)
        .ok_or("missing offset")?;
    let unix_ms = value
        .get("unix_ms")
        .and_then(Json::as_i64)
        .ok_or("missing unix_ms")?;
    let stream = value
        .get("stream")
        .and_then(Json::as_str)
        .and_then(LogStream::from_json)
        .ok_or("missing stream")?;
    let text = value
        .get("text")
        .and_then(Json::as_str)
        .ok_or("missing text")?
        .to_string();
    if offset < 0 || unix_ms < 0 {
        return Err("negative offset or unix_ms".to_string());
    }
    let tag = decode_tag(&value);
    Ok(LogLine {
        offset: offset as u64,
        unix_ms: unix_ms as u64,
        stream,
        text,
        tag,
    })
}
