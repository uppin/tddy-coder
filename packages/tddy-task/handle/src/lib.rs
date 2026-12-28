//! The stateful value types of a background task: its status, its handle, its context, its
//! I/O channels, its line log and the child-exit channel.
//!
//! A library part, not the `:api`: these types hold mutexes and shared state, and a library may
//! not depend on an interface — the interface re-exports them at their old paths. The task body
//! trait and the port over the task registry live beside this part in `tddy-task`'s contract, the
//! terminal capture in the `tddy-task-terminal` library part (re-exported here at its old module
//! paths), and the registry that spawns, tracks and cancels tasks stays in `tddy-task` itself.

pub mod child_exit;
pub mod json_wire;
pub mod status;
pub mod task;
pub mod task_channel;
pub mod task_log;

// The terminal capture moved to its own library part (`tddy-task-terminal`); re-exported as the
// modules they were, so `tddy_task_handle::terminal_capture::…` keeps resolving.
pub use tddy_task_terminal::{screen_dump, terminal_capture};

pub use crate::child_exit::{exit_channel, ChildExit, ExitReceiver, ExitSender, HolderGone};
pub use crate::status::TaskStatus;
pub use crate::task::{
    ChannelKind, Retention, TaskContext, TaskHandle, TaskId, TaskLabels, TaskSpec, LABEL_HOST,
};
pub use crate::task_channel::{AppliedOffset, TaskChannel};
pub use crate::task_log::{
    GrepMatch, GrepQuery, GrepResult, LogLine, LogPage, LogStream, LogTag, TaskLog, TaskLogError,
    DEFAULT_LOG_CAP_BYTES, MAX_GREP_CONTEXT, MAX_GREP_MATCHES, MAX_READ_LINES,
};
pub use crate::terminal_capture::{
    crop, highlighted_rows, CaptureChunk, CroppedCursor, CroppedGrid, GridCursor, GridRegion,
    RowStyles, ScreenSnapshot, StyleRun, TerminalCapture, TerminalColour, TextGrid,
};
