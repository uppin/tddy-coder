//! The port that turns other daemons' key ids into public keys.

use async_trait::async_trait;
use tddy_github_session_token::{Ed25519VerifyingKey as VerifyingKey, KeyId};

/// Where a daemon learns other daemons' public keys.
///
/// A port rather than a concrete type because the answer is deployment-shaped: a LiveKit fleet
/// resolves it off the common room, and a desktop install has no peers at all and answers `None`
/// to every id — its own key is held by the verifier directly.
///
/// Resolving is all a directory does. How a daemon's own key reaches its peers is the transport's
/// business, not this port's: on a LiveKit fleet the key rides in the common-room advertisement the
/// discovery loop publishes on every connection (`tddy_daemon_livekit_api::api::AdvertisedSigningKey`), and
/// that loop lives in a crate this one may not depend on.
///
/// **An implementation answers from what it already holds.** Every token-gated RPC on the daemon
/// authenticates through the synchronous `SessionUserResolver`, which polls
/// [`KeyDirectory::public_key_for`] exactly once
/// ([`DirectorySessionTokenVerifier::verify_now`](crate::DirectorySessionTokenVerifier::verify_now));
/// a lookup still pending on that poll is refused as an unknown key. See that method for what this
/// asks of an I/O-backed directory.
#[async_trait]
pub trait KeyDirectory: Send + Sync {
    /// The public key for `key_id`, or `None` when no peer has announced it.
    ///
    /// `None` is a real answer — an unknown daemon, or one that has not announced yet — and is
    /// distinct from `Err`, which means the lookup itself failed.
    async fn public_key_for(&self, key_id: &KeyId) -> anyhow::Result<Option<VerifyingKey>>;
}

/// The directory of a daemon that belongs to no fleet: it knows no key but its own — which
/// [`DirectorySessionTokenVerifier`](crate::DirectorySessionTokenVerifier) holds directly.
///
/// Tddy Desktop's shape, and every daemon's without a common room.
pub struct StandaloneKeyDirectory;

#[async_trait]
impl KeyDirectory for StandaloneKeyDirectory {
    async fn public_key_for(&self, _key_id: &KeyId) -> anyhow::Result<Option<VerifyingKey>> {
        Ok(None)
    }
}
