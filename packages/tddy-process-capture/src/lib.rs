//! Captures a process before it is killed (`#hard-stop` 2/5): its **root in depth** and its
//! **tree shallowly**, bounded, into one directory with a `summary.json`.
//!
//! - The root, in depth:
//!   - macOS: `sample <pid> 3`, `footprint <pid>` and `vmmap --summary <pid>`;
//!   - Linux: `/proc/<pid>/{status,stat,wchan,stack}`, and each thread's
//!     `/proc/<pid>/task/<tid>/{stat,wchan,stack}` where readable.
//! - The tree, shallowly: one `pid ppid rss command` line per process, listed in-process from the
//!   readings the capture already took of the tree. No program is spawned for it: on a host loaded
//!   enough that spawning takes seconds, a spawned `ps` timed out and the tree was lost.
//!
//! Each tool runs under [`CaptureRequest::tool_timeout`], and the whole capture under
//! [`CaptureRequest::budget`]. A tool that fails, times out, or is not reached before the budget
//! runs out is recorded in the summary with what happened to it; none of them is an error of the
//! capture, which fails only when its directory cannot be written.
//!
//! Every tool is the OS's own and `/proc` is read directly: no external dependency.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

#![allow(unexpected_cfgs)]

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
#[cfg(not(tddy_bazel_api))]
pub(crate) use tddy_metrics::api as metrics_api;
#[cfg(tddy_bazel_api)]
pub(crate) use tddy_metrics_api::api as metrics_api;

use crate::metrics_api::{ProcessReader, ProcessReading};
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
    /// Text already in hand, written to the file as it is: no program, no wait, so no timeout can
    /// cut it.
    Inline { text: String },
}

/// One tool of a capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureTool {
    /// `sample`, `footprint`, `vmmap`, `proc`, `ps` (the tree listing).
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
        #[cfg(target_os = "macos")]
        {
            let pid = root_pid.to_string();
            vec![
                CaptureTool {
                    name: "sample".to_string(),
                    file: "sample.txt".to_string(),
                    kind: ToolKind::Command {
                        program: "sample".to_string(),
                        args: vec![pid.clone(), "3".to_string()],
                    },
                },
                CaptureTool {
                    name: "footprint".to_string(),
                    file: "footprint.txt".to_string(),
                    kind: ToolKind::Command {
                        program: "footprint".to_string(),
                        args: vec![pid.clone()],
                    },
                },
                CaptureTool {
                    name: "vmmap".to_string(),
                    file: "vmmap.txt".to_string(),
                    kind: ToolKind::Command {
                        program: "vmmap".to_string(),
                        args: vec!["--summary".to_string(), pid],
                    },
                },
            ]
        }
        #[cfg(target_os = "linux")]
        {
            vec![CaptureTool {
                name: "proc".to_string(),
                file: "proc.txt".to_string(),
                kind: ToolKind::ProcFiles { pid: root_pid },
            }]
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = root_pid;
            Vec::new()
        }
    }

    /// The shallow tool for `tree_pids`: one line per process into [`PS_FILE`], written from
    /// `readings` without spawning anything. A pid with no reading (it exited, or may not be
    /// inspected) is listed as unreadable rather than left out.
    #[must_use]
    pub fn for_tree(tree_pids: &[u32], readings: &[ProcessReading]) -> CaptureTool {
        let mut text = String::from("PID PPID RSS_KB COMMAND\n");
        for pid in tree_pids {
            match readings.iter().find(|reading| reading.pid == *pid) {
                Some(reading) => text.push_str(&format!(
                    "{} {} {} {}\n",
                    reading.pid,
                    reading.ppid,
                    reading.resident_bytes / 1024,
                    reading.command
                )),
                None => text.push_str(&format!("{pid} - - (unreadable)\n")),
            }
        }
        CaptureTool {
            name: "ps".to_string(),
            file: PS_FILE.to_string(),
            kind: ToolKind::Inline { text },
        }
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
pub async fn capture_process(
    request: CaptureRequest,
    processes: &dyn ProcessReader,
) -> io::Result<CaptureReport> {
    let readings = match processes.walk(&[request.root_pid]) {
        Ok(tree) => tree.processes().to_vec(),
        Err(_) => Vec::new(),
    };
    let mut tree_pids: Vec<u32> = readings.iter().map(|process| process.pid).collect();
    tree_pids.retain(|pid| *pid != request.root_pid);
    tree_pids.insert(0, request.root_pid);
    let tools = capture_tools(
        CaptureTool::for_root(request.root_pid),
        &tree_pids,
        &readings,
    );
    capture_with(request, tree_pids, tools).await
}

/// The order a capture runs its tools in: the tree's listing first, then the `root_tools`.
///
/// The tools share one budget and a slow one spends it, so what comes first is what is always
/// captured. The listing is the one tool that names *every* process of the tree, and it costs
/// nothing (it is [`ToolKind::Inline`]); the in-depth tools (`sample` alone takes its three seconds)
/// are the ones a loaded host starves, and a capture that lost the tree to them would have kept the
/// detail of one process and forgotten which others there were.
#[must_use]
pub fn capture_tools(
    root_tools: Vec<CaptureTool>,
    tree_pids: &[u32],
    readings: &[ProcessReading],
) -> Vec<CaptureTool> {
    let mut tools = vec![CaptureTool::for_tree(tree_pids, readings)];
    tools.extend(root_tools);
    tools
}

/// Capture with the given `tools`, recording `tree_pids` as the tree: each tool in order, each under
/// the tool timeout, all of them under the budget; then `summary.json`.
pub async fn capture_with(
    request: CaptureRequest,
    tree_pids: Vec<u32>,
    tools: Vec<CaptureTool>,
) -> io::Result<CaptureReport> {
    let started = std::time::Instant::now();
    let name = format!(
        "{}-{}",
        chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),
        request.trigger.label()
    );
    let dir = request.out_dir_parent.join(name);
    tokio::fs::create_dir_all(&dir).await?;
    let mut outcomes = Vec::with_capacity(tools.len());
    let mut remaining = request.budget;
    for tool in &tools {
        let tool_started = std::time::Instant::now();
        let status = if remaining.is_zero() && !matches!(tool.kind, ToolKind::Inline { .. }) {
            ToolStatus::SkippedOverBudget
        } else {
            run_tool(tool, &dir, request.tool_timeout.min(remaining)).await
        };
        remaining = remaining.saturating_sub(tool_started.elapsed());
        outcomes.push(ToolOutcome {
            name: tool.name.clone(),
            file: tool.file.clone(),
            status,
            duration_ms: u64::try_from(tool_started.elapsed().as_millis()).unwrap_or(u64::MAX),
        });
    }
    let report = CaptureReport {
        dir: dir.clone(),
        root_pid: request.root_pid,
        trigger: request.trigger,
        tree_pids,
        tools: outcomes,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    };
    let summary = serde_json::to_vec_pretty(&report).map_err(io::Error::other)?;
    tokio::fs::write(dir.join(SUMMARY_FILE), summary).await?;
    Ok(report)
}

/// Run one tool into its file in `dir`, cutting it at `timeout`: a spawned program's stdout is
/// the file and its stderr the failure a non-zero exit records; [`ToolKind::ProcFiles`] is read
/// straight into the file. A tool that is still running at its timeout is killed.
async fn run_tool(tool: &CaptureTool, dir: &Path, timeout: Duration) -> ToolStatus {
    match &tool.kind {
        ToolKind::Command { program, args } => {
            let file = match std::fs::File::create(dir.join(&tool.file)) {
                Ok(file) => file,
                Err(e) => return ToolStatus::Failed(e.to_string()),
            };
            let child = match tokio::process::Command::new(program)
                .args(args)
                .stdout(file)
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()
            {
                Ok(child) => child,
                Err(e) => return ToolStatus::Failed(e.to_string()),
            };
            match tokio::time::timeout(timeout, child.wait_with_output()).await {
                Ok(Ok(output)) if output.status.success() => ToolStatus::Ok,
                Ok(Ok(output)) => ToolStatus::Failed(failure_reason(&output)),
                Ok(Err(e)) => ToolStatus::Failed(e.to_string()),
                Err(_) => ToolStatus::TimedOut,
            }
        }
        ToolKind::Inline { text } => match tokio::fs::write(dir.join(&tool.file), text).await {
            Ok(()) => ToolStatus::Ok,
            Err(e) => ToolStatus::Failed(e.to_string()),
        },
        ToolKind::ProcFiles { pid } => {
            let text = read_proc_files(*pid);
            match tokio::fs::write(dir.join(&tool.file), text).await {
                Ok(()) => ToolStatus::Ok,
                Err(e) => ToolStatus::Failed(e.to_string()),
            }
        }
    }
}

/// What a failed program run records: its stderr, or its exit status when it said nothing.
fn failure_reason(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        format!("exited with {}", output.status)
    } else {
        stderr
    }
}

/// The root files, then each thread's: one `== /proc/<pid>/<file> ==` section per file, holding
/// its content or the error that kept it from being read.
fn read_proc_files(pid: u32) -> String {
    const ROOT_FILES: [&str; 4] = ["status", "stat", "wchan", "stack"];
    const THREAD_FILES: [&str; 3] = ["stat", "wchan", "stack"];
    let mut text = String::new();
    for file in ROOT_FILES {
        push_proc_file(&mut text, pid, None, file);
    }
    let mut tids: Vec<u32> = Vec::new();
    if let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) {
        for entry in tasks.flatten() {
            if let Some(tid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
            {
                tids.push(tid);
            }
        }
    }
    tids.sort_unstable();
    for tid in tids {
        for file in THREAD_FILES {
            push_proc_file(&mut text, pid, Some(tid), file);
        }
    }
    text
}

/// Append one `== /proc/<pid>[/task/<tid>]/<file> ==` section: the file, or its read error.
fn push_proc_file(text: &mut String, pid: u32, tid: Option<u32>, file: &str) {
    let path = match tid {
        Some(tid) => format!("/proc/{pid}/task/{tid}/{file}"),
        None => format!("/proc/{pid}/{file}"),
    };
    text.push_str("== ");
    text.push_str(&path);
    text.push_str(" ==\n");
    match std::fs::read_to_string(&path) {
        Ok(content) => {
            text.push_str(&content);
            if !content.ends_with('\n') {
                text.push('\n');
            }
        }
        Err(e) => {
            text.push_str("read error: ");
            text.push_str(&e.to_string());
            text.push('\n');
        }
    }
}

/// Read a capture directory's `summary.json`.
pub fn read_summary(dir: &Path) -> io::Result<CaptureReport> {
    let bytes = std::fs::read(dir.join(SUMMARY_FILE))?;
    serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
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
