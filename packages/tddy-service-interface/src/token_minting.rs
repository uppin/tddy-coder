//! The port and gate a room-token mint is built from.

use std::sync::Arc;

/// Trait for providing LiveKit tokens. Implementations delegate to credential holders
/// (e.g. TokenGenerator) without exposing credentials to the service layer.
pub trait TokenProvider: Send + Sync + 'static {
    /// Generate a JWT token for the given room and identity.
    fn generate_token(&self, room: &str, identity: &str) -> Result<String, String>;
    /// Token TTL in seconds.
    fn ttl_seconds(&self) -> u64;
}

/// Decides whether the caller presenting `session_token` may mint a room JWT. `true` admits the
/// call; `false` refuses it with `UNAUTHENTICATED`.
///
/// Injected as a closure so this crate never learns what a session token *is*: the daemon passes
/// the very resolver (signature, expiry, access-kind) that gates its every other RPC, and its
/// config stays on the daemon side.
pub type SessionTokenAuthenticator = Arc<dyn Fn(&str) -> bool + Send + Sync>;
