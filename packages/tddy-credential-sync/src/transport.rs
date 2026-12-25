//! The port a peer is reached through, and the shapes that cross it.
//!
//! Nothing here knows what LiveKit is. What a transport must do is advertise this daemon, name the
//! peers it can see, and deliver a sealed payload to one of them — three things a room, a mesh or
//! an in-memory fake can all do.

use subtle::ConstantTimeEq;
use crate::crypto::hmac_sha256;

/// The deployment's shared answer to *"may that daemon hold my credentials?"*.
///
/// Configured (`keyring.group_secret`), never derived and never negotiated. A daemon without one
/// syncs with **nobody** — the absent case is deliberately not "sync with everyone", which is the
/// shape this stack exists to remove.
///
/// Never `Debug`-printed: see the manual implementation below.
#[derive(Clone, PartialEq, Eq)]
pub struct GroupSecret(String);

impl GroupSecret {
    #[must_use]
    pub fn new(secret: impl Into<String>) -> Self {
        Self(secret.into())
    }

    /// The proof this secret produces for `challenge`, which is what actually travels.
    ///
    /// The secret itself is never advertised: a peer proves it holds the same one, so an observer
    /// who captures an advertisement learns nothing it can configure a daemon with.
    #[must_use]
    pub fn proof_for(&self, challenge: &[u8]) -> Vec<u8> {
        hmac_sha256(self.0.as_bytes(), challenge).to_vec()
    }

    /// Whether `proof` is the one this secret would have produced for `challenge`.
    ///
    /// Compared in constant time; a byte-by-byte `==` over a MAC is a timing oracle for the secret.
    #[must_use]
    pub fn verifies(&self, challenge: &[u8], proof: &[u8]) -> bool {
        let expected = hmac_sha256(self.0.as_bytes(), challenge);
        bool::from(expected.as_slice().ct_eq(proof))
    }
}

impl std::fmt::Debug for GroupSecret {
    /// Prints the type and nothing else. A derived `Debug` would put the deployment's authorisation
    /// secret in every log line that formats a struct holding one.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GroupSecret(<redacted>)")
    }
}
