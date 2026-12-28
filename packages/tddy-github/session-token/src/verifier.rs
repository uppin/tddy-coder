//! The verifying side of the `v2` token format, and the parsing it is built on.

use std::time::SystemTime;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};

use crate::claims::{SessionClaims, TOKEN_VERSION};
use crate::error::SessionTokenError;
use crate::key::KeyId;

/// Verifies `v2` tokens against a key the caller has already resolved.
///
/// Stateless and keyless on purpose: verification is two steps — read the `kid`, then check the
/// signature under the key that id names — and the step *between* them is a lookup this crate
/// cannot perform. Splitting them is what keeps the key directory out of the daemon's identity
/// crate.
pub struct SessionTokenVerifier;

impl SessionTokenVerifier {
    /// The key id a token names, read **without** verifying anything.
    ///
    /// The result is untrusted — it says which key to fetch, nothing more. A token is only ever
    /// trusted after [`SessionTokenVerifier::verify`] returns for that key.
    pub fn key_id_of(token: &str) -> Result<KeyId, SessionTokenError> {
        Ok(ParsedToken::parse(token)?.claims.kid)
    }

    /// The expiry (unix seconds) a token claims, read **without** verifying anything.
    ///
    /// For diagnostics only — telling a caller its refused token had expired — and for picking the
    /// fresher of two tokens the caller already holds (a selection, never a trust decision: the
    /// daemon still verifies whichever is sent).
    pub fn unverified_expiry(token: &str) -> Option<u64> {
        ParsedToken::parse(token)
            .ok()
            .map(|parsed| parsed.claims.exp)
    }

    /// Check `token`'s signature under `verifying_key` and its expiry against `now`.
    ///
    /// Rejects a token whose payload `kid` is not [`KeyId::of`] `verifying_key`: a caller that
    /// resolved the wrong key must be told so, not handed claims it did not check.
    pub fn verify(
        token: &str,
        verifying_key: &VerifyingKey,
        now: SystemTime,
    ) -> Result<SessionClaims, SessionTokenError> {
        let parsed = ParsedToken::parse(token)?;
        if parsed.claims.kid != KeyId::of(verifying_key) {
            return Err(SessionTokenError::InvalidSignature);
        }
        verifying_key
            .verify_strict(parsed.signing_input.as_bytes(), &parsed.signature)
            .map_err(|_| SessionTokenError::InvalidSignature)?;
        if unix_seconds(now) > parsed.claims.exp {
            return Err(SessionTokenError::Expired);
        }
        Ok(parsed.claims)
    }
}

/// Whole seconds since the Unix epoch; times at or before the epoch clamp to 0.
pub(crate) fn unix_seconds(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A token taken apart, with nothing about it checked yet.
struct ParsedToken<'a> {
    /// `v2.<payload>` — the bytes the signature covers.
    signing_input: &'a str,
    claims: SessionClaims,
    signature: Signature,
}

impl<'a> ParsedToken<'a> {
    fn parse(token: &'a str) -> Result<Self, SessionTokenError> {
        let (signing_input, signature) =
            token.rsplit_once('.').ok_or(SessionTokenError::Malformed)?;
        let (version, payload) = signing_input
            .split_once('.')
            .ok_or(SessionTokenError::Malformed)?;
        if version != TOKEN_VERSION {
            return Err(if is_a_version_tag(version) {
                SessionTokenError::UnsupportedVersion
            } else {
                SessionTokenError::Malformed
            });
        }
        let payload = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|_| SessionTokenError::Malformed)?;
        let claims: SessionClaims =
            serde_json::from_slice(&payload).map_err(|_| SessionTokenError::Malformed)?;
        let signature: [u8; Signature::BYTE_SIZE] = URL_SAFE_NO_PAD
            .decode(signature)
            .map_err(|_| SessionTokenError::Malformed)?
            .try_into()
            .map_err(|_| SessionTokenError::Malformed)?;
        Ok(Self {
            signing_input,
            claims,
            signature: Signature::from_bytes(&signature),
        })
    }
}

/// `v` followed by digits: the first segment of *some* token format, just not this one.
fn is_a_version_tag(segment: &str) -> bool {
    segment
        .strip_prefix('v')
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}
