//! `tddy-task` — long-running background Task abstraction.
//!
//! Provides:
//! - [`TaskId`], [`TaskStatus`], [`ChannelKind`], [`TaskChannel`], [`TaskHandle`]
//! - [`TaskBody`] / [`TaskContext`] for implementing cancellable task bodies
//! - [`TaskRegistry`] — register, list, spawn, and cancel tasks
//! - [`TerminalCapture`] — bounded replay ring that survives eviction of sticky terminal modes
//! - [`CaptureRecording`] — a capture's retained window on disk, for history after the process

pub mod logged_process;
pub mod registry;
mod registry_monitor;
mod registry_port;
mod registry_restore;
pub mod task_store;
// The interface: the `tddy_task_api` crate, built from the `api/` directory beside this file. The
// implementation depends on it and re-exports it.
pub use crate::logged_process::OsLoggedProcesses;
pub use crate::registry::{TaskRegistry, TaskRegistryFactory};
pub use crate::task_store::{TaskStore, DAEMON_RESTARTED, KEPT_TASK_TTL};
pub use tddy_task_api::api;
pub use tddy_task_api::api::{exit_channel, ChildExit, ExitReceiver, ExitSender, HolderGone};
pub use tddy_task_contract::{
    TaskBody, TaskFilter, TaskRegistryEvent, TaskState, Tasks, TasksFactory,
};
pub use tddy_task_handle::task_log::{
    GrepMatch, GrepQuery, GrepResult, LogLine, LogPage, LogStream, LogTag, TaskLogError,
    DEFAULT_LOG_CAP_BYTES, MAX_GREP_CONTEXT, MAX_GREP_MATCHES, MAX_READ_LINES,
};
// The terminal capture and its recording, the `tddy-task-terminal` library part; re-exported at
// their old paths.
pub use tddy_task_handle::{
    AppliedOffset, ChannelKind, Retention, TaskChannel, TaskContext, TaskHandle, TaskId,
    TaskLabels, TaskLog, TaskSpec, TaskStatus, LABEL_HOST,
};
pub use tddy_task_idle::IdleTimeoutTracker;
pub use tddy_task_terminal::capture_recording::{CaptureRecording, RECORDING_INTERVAL};
pub use tddy_task_terminal::terminal_capture::{
    crop, highlighted_rows, CaptureChunk, CroppedCursor, CroppedGrid, GridCursor, GridRegion,
    RowStyles, ScreenSnapshot, StyleRun, TerminalCapture, TerminalColour, TextGrid,
};
/// The signal a cancellable task body (or a start that runs as one) observes.
pub use tokio_util::sync::CancellationToken;
