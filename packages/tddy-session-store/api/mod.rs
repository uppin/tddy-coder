//! What a caller of the session storage needs without its disk I/O: the error types every layer of
//! the workflow reports through, the on-disk session-directory layout, and the values a declarative
//! session action names in its manifest, discovery result and invocation summary, with the ports
//! that list and run actions.
//!
//! The storage itself — atomic writes — stays in the implementation; `tddy-session-store`
//! re-exports this interface at `tddy_session_store::api`. The session-actions engine and its
//! runtime are `tddy-session-actions`.

pub mod error;
pub mod output;
pub mod session_action_gate;
pub mod session_actions;
