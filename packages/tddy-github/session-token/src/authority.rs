//! The seam between the token format and key distribution: whoever can answer "is this token
//! genuine" without the verifier learning how a peer's key was found.

use async_trait::async_trait;

use crate::claims::SessionClaims;
use crate::error::SessionTokenError;

/// Decides whether a session token is genuine, whichever daemon signed it.
///
/// The seam between the format (this crate) and key distribution (the daemon's identity crate):
/// the auth service verifies through one of these and never learns how a peer's key was found.
/// `tddy_daemon_auth_session_tokens::DirectorySessionTokenVerifier` is the daemon's implementation.
#[async_trait]
pub trait SessionTokenAuthority: Send + Sync {
    /// The claims of `token` once its signature and expiry have been checked under the key it
    /// names; otherwise the reason it was refused.
    async fn verify(&self, token: &str) -> Result<SessionClaims, SessionTokenError>;
}
