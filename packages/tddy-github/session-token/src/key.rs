//! The key id a token names: derived from the signing key's public half, never assigned.

use std::fmt;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::pkcs8::EncodePublicKey;
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::SessionTokenError;

/// How many bytes of the SPKI digest a [`KeyId`] keeps. 128 bits: far past any collision a fleet
/// of daemons could produce, and short enough to read in a log line.
const KEY_ID_BYTES: usize = 16;

/// Names the key that signed a token: the SHA-256 digest of the key's SPKI DER encoding, truncated
/// to 16 bytes, then base64url without padding.
///
/// Derived from the public key rather than assigned, so two daemons cannot collide on one and a
/// daemon cannot change its own id without changing its key. The same derivation is also why a
/// resolved key never goes stale: an id names exactly one key, forever.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct KeyId(String);

impl KeyId {
    /// The id the given public key has, by definition.
    pub fn of(verifying_key: &VerifyingKey) -> Self {
        let digest = Sha256::digest(spki_der(verifying_key));
        Self(URL_SAFE_NO_PAD.encode(&digest[..KEY_ID_BYTES]))
    }

    /// Read an id back off the wire, rejecting anything that is not the shape [`KeyId::of`] emits.
    ///
    /// "The shape" is exact: 16 bytes in canonical unpadded base64url. A non-canonical spelling of
    /// the same bytes is refused rather than normalised, so one key can never be named two ways.
    pub fn parse(value: &str) -> Result<Self, SessionTokenError> {
        let bytes = URL_SAFE_NO_PAD
            .decode(value)
            .map_err(|_| SessionTokenError::Malformed)?;
        if bytes.len() != KEY_ID_BYTES || URL_SAFE_NO_PAD.encode(&bytes) != value {
            return Err(SessionTokenError::Malformed);
        }
        Ok(Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for KeyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for KeyId {
    type Error = SessionTokenError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<KeyId> for String {
    fn from(key_id: KeyId) -> Self {
        key_id.0
    }
}

/// A public key's SPKI DER encoding — what a daemon publishes, and what a [`KeyId`] digests.
pub fn spki_der(verifying_key: &VerifyingKey) -> Vec<u8> {
    verifying_key
        .to_public_key_der()
        // An Ed25519 key is 32 bytes under one fixed algorithm identifier; there is no input on
        // which the encoder can fail.
        .expect("an Ed25519 public key always encodes as SPKI DER")
        .as_bytes()
        .to_vec()
}
