//! An orchestrator's request for access to paths beyond its reach, as the values its host and its
//! operator exchange.

use std::path::PathBuf;
use std::time::Duration;

use crate::path_grants::PathGrantMode;

/// The pending-question kind an access request is announced as.
pub const PATH_ACCESS_QUESTION_KIND: &str = "path_access";

/// How long `RequestPathAccess` waits for the operator before answering denied.
pub const PATH_ACCESS_WAIT: Duration = Duration::from_secs(600);

/// One request waiting for the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPathAccess {
    pub request_id: String,
    pub session_id: String,
    pub paths: Vec<PathBuf>,
    pub mode: PathGrantMode,
    pub reason: String,
    pub requested_at_unix_ms: u64,
}

/// How a request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathAccessOutcome {
    Allowed,
    Denied,
    TimedOut,
}

/// Why an answer was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathAccessAnswerError {
    /// No request of that id waits for that session — answered already, timed out, or never made.
    NotPending { request_id: String },
    /// The grant could not be written; the request still waits.
    GrantNotWritten(String),
}
