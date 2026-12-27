//! The interface of `tddy-session-tool-client`: the transport/envelope vocabulary, protocol
//! constants, and client bounds shared with the daemon's RPC handlers.
//!
//! This file is the crate root of the `tddy_session_tool_client_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
