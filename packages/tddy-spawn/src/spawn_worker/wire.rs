//! The worker's wire format: every request carries an id, and every line the worker writes back —
//! an event about a request still running, or its result — names the id it answers. That is what
//! lets several requests be in flight at once without a caller ever reading another's answer.

use serde::{Deserialize, Serialize};

use super::{WorkerRequest, WorkerResponse};

/// Identifies one request for as long as it is in flight. Assigned by the client, echoed by the worker.
pub type RequestId = u64;

/// A request as it crosses the pipe: `{"id":N,"op":…,"payload":…}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerEnvelope {
    pub id: RequestId,
    #[serde(flatten)]
    pub request: WorkerRequest,
}

/// One line from the worker: an event about request `id`, its terminal result, or a log record of
/// the worker process.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "line")]
pub enum WorkerLine {
    #[serde(rename = "event")]
    Event { id: RequestId, event: WorkerEvent },
    #[serde(rename = "result")]
    Result {
        id: RequestId,
        response: WorkerResponse,
    },
    /// A record the worker process logged. A worker started by exec has no logger of the daemon's,
    /// so it writes its records here and the daemon logs them under the record's own target — one
    /// log for both processes, as when the worker was a bare fork that inherited the logger.
    #[serde(rename = "log")]
    Log {
        level: WorkerLogLevel,
        target: String,
        message: String,
    },
}

/// The level of a [`WorkerLine::Log`] record: `log::Level` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkerLogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl From<log::Level> for WorkerLogLevel {
    fn from(level: log::Level) -> Self {
        match level {
            log::Level::Error => Self::Error,
            log::Level::Warn => Self::Warn,
            log::Level::Info => Self::Info,
            log::Level::Debug => Self::Debug,
            log::Level::Trace => Self::Trace,
        }
    }
}

impl From<WorkerLogLevel> for log::Level {
    fn from(level: WorkerLogLevel) -> Self {
        match level {
            WorkerLogLevel::Error => Self::Error,
            WorkerLogLevel::Warn => Self::Warn,
            WorkerLogLevel::Info => Self::Info,
            WorkerLogLevel::Debug => Self::Debug,
            WorkerLogLevel::Trace => Self::Trace,
        }
    }
}

/// Something that happened to a request before its result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum WorkerEvent {
    /// The request's child process is running, with this pid.
    #[serde(rename = "started")]
    Started { pid: u32 },
    /// A throttled line of the clone's progress.
    #[serde(rename = "clone_progress")]
    CloneProgress(crate::git_progress::GitProgress),
    /// The request's spawned child ended: the worker's wait thread reaped it. Written after the
    /// request's result, for as long as the worker holds the child — see [`crate::child_exit`].
    #[serde(rename = "exited")]
    Exited {
        pid: u32,
        code: Option<i32>,
        signal: Option<i32>,
    },
}
