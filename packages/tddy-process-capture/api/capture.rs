//! A capture as values, and the port that takes one.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// What a single tool is given when the request names no timeout of its own.
pub const DEFAULT_TOOL_TIMEOUT: Duration = Duration::from_secs(5);

/// Why a process was captured. It names the capture directory (`<UTC time>-<label>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTrigger {
    /// A termination task's grace ran out while the agent was still running.
    StopGraceExpired,
    /// The freeze watchdog found the session all quiet mid-turn for its configured time
    /// (`#hard-stop` 4/5).
    QuietTooLong,
}

impl CaptureTrigger {
    /// The label a capture directory is named with: `stop-grace-expired`, `quiet-too-long`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::StopGraceExpired => "stop-grace-expired",
            Self::QuietTooLong => "quiet-too-long",
        }
    }
}

/// What to capture, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    /// The process captured in depth. Its tree is captured shallowly.
    pub root_pid: u32,
    pub trigger: CaptureTrigger,
    /// The directory the capture's own directory is created in, e.g.
    /// `<session dir>/artifacts/freeze-captures`. Created when missing.
    pub out_dir_parent: PathBuf,
    /// The whole capture's bound. A tool still running when it runs out is cut, and a tool not yet
    /// started is recorded as [`ToolStatus::SkippedOverBudget`].
    pub budget: Duration,
    /// One tool's bound.
    pub tool_timeout: Duration,
}

/// What happened to one tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Ok,
    /// It exited non-zero, or could not be started: the reason, with its stderr.
    Failed(String),
    /// It was still running at its timeout, or when the budget ran out, and was killed.
    TimedOut,
    /// The budget had run out before it could start.
    SkippedOverBudget,
}

/// One tool's line in the summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolOutcome {
    pub name: String,
    pub file: String,
    pub status: ToolStatus,
    pub duration_ms: u64,
}

/// What a capture wrote: the content of its `summary.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureReport {
    /// The capture's directory: `<out_dir_parent>/<UTC time>-<trigger label>`.
    pub dir: PathBuf,
    pub root_pid: u32,
    pub trigger: CaptureTrigger,
    /// Every process of the root's tree, the root first.
    pub tree_pids: Vec<u32>,
    pub tools: Vec<ToolOutcome>,
    pub duration_ms: u64,
}

/// What captures a process. The OS's own tools in the daemon; a test substitutes one it controls.
#[async_trait]
pub trait AgentCapturer: Send + Sync {
    async fn capture(&self, request: CaptureRequest) -> io::Result<CaptureReport>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_for_an_expired_grace_is_labelled_so() {
        assert_eq!(
            CaptureTrigger::StopGraceExpired.label(),
            "stop-grace-expired"
        );
    }
}
