//! Captures a process before it is killed (`#hard-stop` 2/5): its **root in depth** and its
//! **tree shallowly**, bounded, into one directory with a `summary.json`.
//!
//! - The root, in depth:
//!   - macOS: `sample <pid> 3`, `footprint <pid>` and `vmmap --summary <pid>`;
//!   - Linux: `/proc/<pid>/{status,stat,wchan,stack}`, and each thread's
//!     `/proc/<pid>/task/<tid>/{stat,wchan,stack}` where readable.
//! - The tree, shallowly: one `ps -o pid,ppid,stat,wchan,rss,etime,command` line per process.
//!
//! Each tool runs under [`CaptureRequest::tool_timeout`], and the whole capture under
//! [`CaptureRequest::budget`]. A tool that fails, times out, or is not reached before the budget
//! runs out is recorded in the summary with what happened to it; none of them is an error of the
//! capture, which fails only when its directory cannot be written.
//!
//! Every tool is the OS's own and `/proc` is read directly: no external dependency.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The summary every capture directory holds: a [`CaptureReport`] as JSON.
pub const SUMMARY_FILE: &str = "summary.json";

/// The file the tree's `ps` lines are written to.
pub const PS_FILE: &str = "ps.txt";

/// What a single tool is given when the request names no timeout of its own.
pub const DEFAULT_TOOL_TIMEOUT: Duration = Duration::from_secs(5);

/// Why a process was captured. It names the capture directory (`<UTC time>-<label>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTrigger {
    /// A termination task's grace ran out while the agent was still running.
    StopGraceExpired,
}

impl CaptureTrigger {
    /// The label a capture directory is named with: `stop-grace-expired`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::StopGraceExpired => "stop-grace-expired",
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

/// How one tool is run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolKind {
    /// A program spawned with `args`; its stdout is the tool's file, its stderr the error a
    /// failure records.
    Command { program: String, args: Vec<String> },
    /// `/proc/<pid>/{status,stat,wchan,stack}` and each thread's `stat`, `wchan` and `stack`,
    /// read directly into one file. A file that cannot be read (`stack` needs privileges) is
    /// written as the error that kept it from being read.
    ProcFiles { pid: u32 },
}

/// One tool of a capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureTool {
    /// `sample`, `footprint`, `vmmap`, `proc`, `ps`.
    pub name: String,
    /// The file, inside the capture directory, the tool's output is written to.
    pub file: String,
    pub kind: ToolKind,
}

impl CaptureTool {
    /// This platform's in-depth tools for `root_pid`: `sample`, `footprint` and `vmmap` on macOS,
    /// the `/proc` reads on Linux, none elsewhere.
    #[must_use]
    pub fn for_root(root_pid: u32) -> Vec<CaptureTool> {
        // TODO(freeze-capture): implement
        let _ = root_pid;
        todo!("CaptureTool::for_root")
    }

    /// The shallow tool for `tree_pids`: one `ps` over them all, into [`PS_FILE`].
    #[must_use]
    pub fn for_tree(tree_pids: &[u32]) -> CaptureTool {
        // TODO(freeze-capture): implement
        let _ = tree_pids;
        todo!("CaptureTool::for_tree")
    }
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

/// Capture `request.root_pid` in depth and its tree shallowly, with this platform's tools
/// ([`CaptureTool::for_root`], [`CaptureTool::for_tree`]), within the request's budget.
///
/// Fails only when the capture directory or its summary cannot be written.
pub async fn capture_process(request: CaptureRequest) -> io::Result<CaptureReport> {
    // TODO(freeze-capture): implement — walk the tree (tddy_metrics::process_tree::ProcessTree),
    // then capture_with.
    let _ = request;
    todo!("capture_process")
}

/// Capture with the given `tools`, recording `tree_pids` as the tree: each tool in order, each under
/// the tool timeout, all of them under the budget; then `summary.json`.
pub async fn capture_with(
    request: CaptureRequest,
    tree_pids: Vec<u32>,
    tools: Vec<CaptureTool>,
) -> io::Result<CaptureReport> {
    // TODO(freeze-capture): implement
    let _ = (request, tree_pids, tools);
    todo!("capture_with")
}

/// Read a capture directory's `summary.json`.
pub fn read_summary(dir: &Path) -> io::Result<CaptureReport> {
    // TODO(freeze-capture): implement
    let _ = dir;
    todo!("read_summary")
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
