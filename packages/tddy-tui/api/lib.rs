//! The interface of `tddy-tui`: a running virtual TUI's channels, the port that opens one, and the
//! repaint request.
//!
//! What renders stays out: the virtual TUI itself and the views it is opened on are the
//! implementation's; `tddy-tui` implements the port and re-exports this interface.
//!
//! This file is the crate root of the `tddy_tui_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
