//! In-process TUI testing: VT100 screen parsing and VirtualTui input encoding.
//!
//! Use [`TuiTestkit`] with [`tddy_service::start_virtual_tui_session`] to drive a headless
//! ratatui session from async tests without gRPC or subprocesses.

mod tui_testkit;

pub use tddy_e2e_screen::{
    encode_resize, event_to_bytes, input_encoding, screen_parser, ScreenParser,
};
pub use tui_testkit::TuiTestkit;
