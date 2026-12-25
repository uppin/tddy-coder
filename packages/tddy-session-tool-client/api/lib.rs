//! The interface of `tddy-session-tool-client`: the transport/envelope vocabulary, protocol
//! constants, and client bounds shared with the daemon's RPC handlers.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_session_tool_client_api`
//! crate, and the implementation re-exports it; under Cargo this file is never compiled (the
//! parent's `src/lib.rs` includes `mod.rs` directly).

#[path = "mod.rs"]
pub mod api;
