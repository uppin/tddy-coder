//! The interface of `tddy-agent-backend`: the ACP update values a coding-agent session streams.
//!
//! The [`crate::api`] module holds what a caller of an ACP conversation reads while the turn
//! runs: the `AcpUpdate` stream values and the tool-call status they carry. What runs — the
//! driver, its child process and its hooks — stays in the implementation; `tddy-agent-backend`
//! re-exports this interface at its old paths.
//!
//! This file is the crate root of the `tddy_agent_backend_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
