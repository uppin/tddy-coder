//! The terminal capture of a background task: the bounded replay ring that keeps the most recent
//! output of a PTY so a late subscriber can be shown what is on screen, the screen model behind
//! its snapshots, the text grid a tool reads, and the recording of a capture's window on disk so
//! a stopped session's history pages like the live terminal's did.
//!
//! A library part, not the `:api`: these types carry state between calls (the ring, the screen
//! model) and the recording does disk I/O through the filesystem port — a library holds no
//! domain decision and answers no port, and the task interface re-exports the values at their
//! old paths.

pub mod capture_recording;
pub mod screen_dump;
pub mod terminal_capture;

pub use crate::capture_recording::{CaptureRecording, RECORDING_INTERVAL};
pub use crate::terminal_capture::{
    crop, highlighted_rows, CaptureChunk, CroppedCursor, CroppedGrid, GridCursor, GridRegion,
    RowStyles, ScreenSnapshot, StyleRun, TerminalCapture, TerminalColour, TextGrid,
};
