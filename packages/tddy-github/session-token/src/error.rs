//! Why a session token was rejected.

use std::fmt;

use crate::key::KeyId;

/// Why a token was rejected.
///
/// [`SessionTokenError::UnknownKeyId`] is the one case a *retry* can fix: the token is
/// well-formed and names a daemon whose key this one has not learned yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionTokenError {
    /// The signature does not verify under the key the token names.
    InvalidSignature,
    /// Not three segments, or a segment that is not the base64url/JSON it must be.
    Malformed,
    /// Well-formed and correctly signed, but `exp` has passed.
    Expired,
    /// A token of a format this verifier does not implement — a `v1` token, most of all.
    UnsupportedVersion,
    /// Well-formed, but no public key is known for the `kid` it names.
    UnknownKeyId(KeyId),
}

impl fmt::Display for SessionTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSignature => f.write_str("session token signature is not valid"),
            Self::Malformed => f.write_str("session token is malformed"),
            Self::Expired => f.write_str("session token has expired"),
            Self::UnsupportedVersion => f.write_str("session token is not a v2 token"),
            Self::UnknownKeyId(kid) => write!(f, "no public key is known for key id {kid}"),
        }
    }
}

impl std::error::Error for SessionTokenError {}
