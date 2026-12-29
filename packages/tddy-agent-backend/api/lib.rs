//! The interface of `tddy-agent-backend`: the coding-backend port and the ACP update values.
//!
//! The [`crate::api`] module holds the `CodingBackend` port with its values, and what a caller of an ACP conversation reads while the turn
//! runs: the `AcpUpdate` stream values and the tool-call status they carry. What runs — the
//! driver, its child process and its hooks — stays in the implementation; `tddy-agent-backend`
//! re-exports this interface at its old paths.
//!
//! This file is the crate root of the `tddy_agent_backend_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
