//! `tddy-task` — long-running background Task abstraction.
//!
//! Provides:
//! - [`TaskId`], [`TaskStatus`], [`ChannelKind`], [`TaskChannel`], [`TaskHandle`]
//! - [`TaskBody`] / [`TaskContext`] for implementing cancellable task bodies
//! - [`TaskRegistry`] — register, list, spawn, and cancel tasks
//! - [`TerminalCapture`] — bounded replay ring that survives eviction of sticky terminal modes
//! - [`CaptureRecording`] — a capture's retained window on disk, for history after the process

pub mod capture_recording;
#[cfg(test)]
mod child_exit;
mod json_wire;
pub mod logged_process;
pub mod registry;
mod registry_monitor;
mod registry_restore;
mod screen_dump;
pub mod task;
pub mod task_channel;
pub mod task_log;
pub mod task_store;
pub mod terminal_capture;

// The interface: the `tddy_task_api` crate, built from the `api/` directory beside this file. The
// implementation depends on it and re-exports it.
pub use tddy_task_api::api;
pub use tddy_task_api::api::{exit_channel, ChildExit, ExitReceiver, ExitSender, HolderGone};
pub use tddy_task_idle::IdleTimeoutTracker;

pub use crate::task_channel::AppliedOffset;
pub use crate::task_channel::TaskChannel;
pub use capture_recording::{CaptureRecording, RECORDING_INTERVAL};
pub use logged_process::LoggedProcess;
pub use registry::{TaskFilter, TaskRegistry, TaskRegistryEvent, TaskState};
pub use task::{
    ChannelKind, Retention, TaskBody, TaskContext, TaskHandle, TaskId, TaskLabels, TaskSpec,
    TaskStatus, LABEL_HOST,
};
pub use task_log::{
    GrepMatch, GrepQuery, GrepResult, LogLine, LogPage, LogStream, LogTag, TaskLog, TaskLogError,
    DEFAULT_LOG_CAP_BYTES, MAX_GREP_CONTEXT, MAX_GREP_MATCHES, MAX_READ_LINES,
};
pub use task_store::{TaskStore, DAEMON_RESTARTED, KEPT_TASK_TTL};
pub use terminal_capture::{
    crop, highlighted_rows, CaptureChunk, CroppedCursor, CroppedGrid, GridCursor, GridRegion,
    RowStyles, ScreenSnapshot, StyleRun, TerminalCapture, TerminalColour, TextGrid,
};
/// The signal a cancellable task body (or a start that runs as one) observes.
pub use tokio_util::sync::CancellationToken;
