//! The project inbox's wait limit.

/// The longest a notification wait is held, whatever `timeout_ms` asks: the remote-call clamp
/// (`tddy_session_tool_client::MAX_REMOTE_BLOCK_MS`), which this crate does not depend on.
pub const MAX_WAIT_MS: u64 = 20_000;
