//! How long a host is asked whether it serves an orchestrator's terminal.

use std::time::Duration;

/// How long a daemon waits for a peer to say whether it serves an orchestrator's terminal.
///
/// The hook is held on the child's host while it asks, so this is the longest the question can delay
/// Claude's own prompt. A peer that does not answer within it, or answers with an error, is absent.
/// Deliberately shorter than the peer-forward deadline (`CommonRoom::forward_timeout`), which is
/// sized for calls the peer spends real work on.
pub const PEER_PRESENCE_TIMEOUT: Duration = Duration::from_secs(3);
