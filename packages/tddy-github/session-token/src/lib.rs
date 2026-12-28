//! Session tokens signed by the **minting daemon's own Ed25519 key**, verifiable by any daemon
//! that can resolve that key — with no secret shared between them.
//!
//! Token format: `v2.<base64url(json payload)>.<base64url(ed25519 signature)>`, the signature
//! covering the ASCII bytes `v2.<base64url(json payload)>`. The payload carries the GitHub
//! identity, `iat`/`exp`, and a **`kid`** naming the key that signed it. A verifier reads `kid`
//! first, resolves the public key it names, and only then checks the signature — which is what
//! lets a fleet authenticate each other's tokens without every daemon holding one secret.
//!
//! This crate owns the format; it does not own **key material or key distribution**. It takes an
//! `ed25519_dalek::SigningKey` and hands back a `VerifyingKey`-shaped question, because it sits
//! *below* the daemon's identity boundary in the crate graph: the crate that generates, persists
//! and publishes the keypair (`tddy-daemon-auth`) depends on this one, so a type from there cannot
//! appear in these signatures. What it offers that crate instead is [`SessionTokenAuthority`] —
//! "is this token genuine, whoever signed it" — which the OAuth service of `tddy-github` verifies
//! through without knowing how a peer's key is found.
//!
//! See `packages/tddy-github/docs/session-token.md` for the format in full.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::pkcs8::EncodePublicKey;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Domain model for a GitHub user (not proto — converted in the auth service).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubUser {
    pub id: u64,
    pub login: String,
    pub avatar_url: String,
    pub name: String,
}

/// The public-key type this crate's verifier is written in, so a dependent can name it without
/// depending on `ed25519-dalek` itself.
pub use ed25519_dalek::SigningKey as Ed25519SigningKey;
pub use ed25519_dalek::VerifyingKey as Ed25519VerifyingKey;

/// Version prefix / first token segment. A `v1` token presented to a `v2` verifier is
/// [`SessionTokenError::UnsupportedVersion`], never a signature failure — the distinction is what
/// makes a rollout diagnosable.
pub const TOKEN_VERSION: &str = "v2";

/// Lifetime of a freshly minted session token. Short by design: the web client refreshes well
/// before expiry (the auth service's `RefreshSession`), and a leaked token is only valid for this
/// window.
pub const SESSION_TOKEN_TTL: Duration = Duration::from_secs(5 * 60);

/// Lifetime of a session agent's own token ([`SessionTokenSigner::mint_agent`]), at spawn and at
/// every renewal. An agent holds no refresh token: its `tddy-tools --mcp` renews this one over the
/// daemon socket before it runs out (`tddy_daemon_auth::SessionTokens::renew_agent`), so a session
/// that outlives one TTL keeps its tools.
pub const AGENT_TOKEN_TTL: Duration = Duration::from_secs(86_400);

/// Lifetime of a freshly minted refresh token. Long by design and slid forward on every refresh:
/// an actively-used session never has to re-login, while a device untouched for this long does.
/// The refresh token is never sent on normal RPCs — it is used only to mint access tokens.
pub const REFRESH_TOKEN_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How many bytes of the SPKI digest a [`KeyId`] keeps. 128 bits: far past any collision a fleet
/// of daemons could produce, and short enough to read in a log line.
const KEY_ID_BYTES: usize = 16;

/// Which credential a token is: a short-lived [`TokenKind::Access`] token that authenticates
/// RPCs, or a long-lived [`TokenKind::Refresh`] token that only mints access tokens. Enforcing
/// the kind keeps the two roles strictly separate — an access token cannot mint, and a refresh
/// token cannot authenticate an RPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenKind {
    /// Short-lived credential presented on every RPC.
    Access,
    /// Long-lived credential presented only to `RefreshSession` to mint access tokens.
    Refresh,
}

/// Who, besides the user it names, a token was minted for. Absent on a user's own token.
///
/// A token minted for a session's agent names the user the agent acts for — the login a peer maps
/// to an OS user — and says it is the agent's, so a daemon can tell the main agent's call from the
/// user's. The signature covers it, so a user's token cannot be rewritten to claim it; a value this
/// verifier does not know is malformed rather than read as a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenPrincipal {
    /// Minted for a session's agent (its `tddy-tools --mcp` server), under the user it acts for.
    Agent,
    /// Minted by a daemon for its own call to a peer daemon relaying the user's sessions'
    /// notifications (n5, cross-host watches): only a daemon holds a signing key, so a token with
    /// this principal is a daemon's, never an agent's or a person's.
    Relay,
}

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

/// What a `v2` token carries. Identical to the `v1` payload but for [`SessionClaims::kid`], which
/// is what makes the token verifiable by a daemon that never held the signer's secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionClaims {
    /// The key that signed this token — see [`KeyId`].
    pub kid: KeyId,
    pub id: u64,
    pub login: String,
    pub avatar_url: String,
    pub name: String,
    pub iat: u64,
    pub exp: u64,
    /// Required: every `v2` signer writes it, so a payload without one is not a token this format
    /// ever produced and is refused as malformed rather than read as an access token.
    pub kind: TokenKind,
    /// `Some` only on a token minted for an agent ([`SessionTokenSigner::mint_agent`]). Omitted from
    /// a user's token, so a user token is byte-for-byte what it was before this claim existed, and
    /// a token minted before it existed reads as the user's it was. A verifier that predates it
    /// ignores it and reads an agent's token as the user's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal: Option<TokenPrincipal>,
    /// The session an agent's token was minted for ([`SessionTokenSigner::mint_agent`]): the
    /// session whose standing role decides what the agent may ask for. Omitted from a user's
    /// token and from an agent token minted before it existed, both of which read as `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

impl SessionClaims {
    /// The GitHub identity these claims assert.
    pub fn user(&self) -> GitHubUser {
        GitHubUser {
            id: self.id,
            login: self.login.clone(),
            avatar_url: self.avatar_url.clone(),
            name: self.name.clone(),
        }
    }
}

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

/// Decides whether a session token is genuine, whichever daemon signed it.
///
/// The seam between the format (this crate) and key distribution (the daemon's identity crate):
/// the auth service verifies through one of these and never learns how a peer's key was found.
/// `tddy_daemon_auth::DirectorySessionTokenVerifier` is the daemon's implementation.
#[async_trait]
pub trait SessionTokenAuthority: Send + Sync {
    /// The claims of `token` once its signature and expiry have been checked under the key it
    /// names; otherwise the reason it was refused.
    async fn verify(&self, token: &str) -> Result<SessionClaims, SessionTokenError>;
}

/// Mints `v2` tokens with one daemon's key.
///
/// Holds the private key, so it is constructed from whatever owns the key material — see
/// `tddy_daemon_auth::DaemonSigningKey`. Cloning copies the key; each copy zeroes its bytes on drop.
#[derive(Clone)]
pub struct SessionTokenSigner {
    signing_key: SigningKey,
    key_id: KeyId,
}

impl SessionTokenSigner {
    /// Take ownership of a daemon's signing key. The id it stamps is derived from the key's
    /// public half ([`KeyId::of`]) rather than taken from the caller, so a signer cannot be built
    /// that mints tokens no verifier could resolve.
    pub fn new(signing_key: SigningKey) -> Self {
        let key_id = KeyId::of(&signing_key.verifying_key());
        Self {
            signing_key,
            key_id,
        }
    }

    /// The id this signer stamps into every token it mints.
    pub fn key_id(&self) -> &KeyId {
        &self.key_id
    }

    /// The public half — what peers verify this signer's tokens with.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    /// Mint an access token for `user` valid for [`SESSION_TOKEN_TTL`] from now.
    pub fn mint_access(&self, user: &GitHubUser) -> String {
        self.mint_kind_with_issued_at(
            user,
            TokenKind::Access,
            SystemTime::now(),
            SESSION_TOKEN_TTL,
        )
    }

    /// Mint a refresh token for `user` valid for [`REFRESH_TOKEN_TTL`] from now.
    pub fn mint_refresh(&self, user: &GitHubUser) -> String {
        self.mint_kind_with_issued_at(
            user,
            TokenKind::Refresh,
            SystemTime::now(),
            REFRESH_TOKEN_TTL,
        )
    }

    /// Mint an access token for `user` valid for `ttl` from now.
    pub fn mint(&self, user: &GitHubUser, ttl: Duration) -> String {
        self.mint_kind_with_issued_at(user, TokenKind::Access, SystemTime::now(), ttl)
    }

    /// Mint an access token for a session's agent acting for `user`, valid for `ttl` from now: it
    /// names `user`, carries [`TokenPrincipal::Agent`] and the `session_id` it was minted for.
    pub fn mint_agent(&self, user: &GitHubUser, ttl: Duration, session_id: &str) -> String {
        self.mint_agent_with_issued_at(user, SystemTime::now(), ttl, session_id)
    }

    /// [`Self::mint_agent`] issued at `issued_at` (expiry = `issued_at + ttl`): the clock seam that
    /// lets tests produce an already-expired agent token without sleeping.
    pub fn mint_agent_with_issued_at(
        &self,
        user: &GitHubUser,
        issued_at: SystemTime,
        ttl: Duration,
        session_id: &str,
    ) -> String {
        let iat = unix_seconds(issued_at);
        self.sign(SessionClaims {
            principal: Some(TokenPrincipal::Agent),
            session_id: Some(session_id.to_string()),
            ..self.claims_for(user, TokenKind::Access, iat, ttl)
        })
    }

    /// Mint a short-lived token for this daemon's own relay call to a peer, on behalf of `user`: it
    /// names `user` and carries [`TokenPrincipal::Relay`].
    pub fn mint_relay(&self, user: &GitHubUser, ttl: Duration) -> String {
        let iat = unix_seconds(SystemTime::now());
        self.sign(SessionClaims {
            principal: Some(TokenPrincipal::Relay),
            ..self.claims_for(user, TokenKind::Access, iat, ttl)
        })
    }

    /// Mint an access token whose issue time is `issued_at` (expiry = `issued_at + ttl`). The clock
    /// seam lets tests produce already-expired tokens deterministically without sleeping.
    pub fn mint_with_issued_at(
        &self,
        user: &GitHubUser,
        issued_at: SystemTime,
        ttl: Duration,
    ) -> String {
        self.mint_kind_with_issued_at(user, TokenKind::Access, issued_at, ttl)
    }

    /// Mint a token of `kind` whose issue time is `issued_at` (expiry = `issued_at + ttl`). The
    /// general seam behind the access/refresh helpers.
    pub fn mint_kind_with_issued_at(
        &self,
        user: &GitHubUser,
        kind: TokenKind,
        issued_at: SystemTime,
        ttl: Duration,
    ) -> String {
        self.sign(self.claims_for(user, kind, unix_seconds(issued_at), ttl))
    }

    /// A user's claims of `kind`, issued at `iat` for `ttl`, naming this signer's key.
    fn claims_for(
        &self,
        user: &GitHubUser,
        kind: TokenKind,
        iat: u64,
        ttl: Duration,
    ) -> SessionClaims {
        SessionClaims {
            kid: self.key_id.clone(),
            id: user.id,
            login: user.login.clone(),
            avatar_url: user.avatar_url.clone(),
            name: user.name.clone(),
            iat,
            exp: iat.saturating_add(ttl.as_secs()),
            kind,
            principal: None,
            session_id: None,
        }
    }

    /// `claims` signed as a `v2` token.
    fn sign(&self, claims: SessionClaims) -> String {
        // Serialization of a plain struct of owned primitives cannot fail.
        let payload_json = serde_json::to_vec(&claims).expect("SessionClaims serializes");
        let signing_input = format!("{TOKEN_VERSION}.{}", URL_SAFE_NO_PAD.encode(payload_json));
        let signature = self.signing_key.sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        )
    }
}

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

/// Whole seconds since the Unix epoch; times at or before the epoch clamp to 0.
fn unix_seconds(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    use super::*;

    const THE_LOGIN: &str = "operator";

    #[test]
    fn a_token_verifies_under_the_public_half_of_the_key_that_signed_it() {
        // Given a daemon's signer
        let signer = a_signer_for(the_first_key());

        // When it mints an access token and that token is verified under its public key
        let token = signer.mint_access(&an_operator());
        let claims = SessionTokenVerifier::verify(&token, &the_first_key().verifying_key(), now());

        // Then the claims come back naming the operator and the key that signed them
        assert_eq!(
            claims.map(|claims| (claims.login, claims.kid)),
            Ok((
                THE_LOGIN.to_string(),
                KeyId::of(&the_first_key().verifying_key())
            ))
        );
    }

    #[test]
    fn verify_rejects_a_token_carrying_another_keys_signature() {
        // Given one daemon's token and another daemon's signature over its own token
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let forgery = a_signer_for(the_second_key()).mint_access(&an_operator());

        // When the second signature is spliced onto the first token's payload
        //
        // Both segments are canonical base64url the encoder itself produced, so this rejection is
        // the signature check and nothing else — unlike editing a character of the encoding, which
        // a decoder may refuse before any key is consulted.
        let spliced = format!(
            "{}.{}",
            payload_segment(&token),
            signature_segment(&forgery)
        );

        // Then it is refused as an invalid signature
        assert_eq!(
            SessionTokenVerifier::verify(&spliced, &the_first_key().verifying_key(), now())
                .map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    #[test]
    fn verify_rejects_a_v1_token_as_an_unsupported_version() {
        // Given a token in the HMAC format this one replaces
        let v1 = a_v1_token();

        // When a v2 verifier is given it
        let refusal = SessionTokenVerifier::verify(&v1, &the_first_key().verifying_key(), now());

        // Then it says so by version, not by signature — a rollout must be diagnosable
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::UnsupportedVersion)
        );
    }

    #[test]
    fn verify_rejects_a_token_that_names_a_key_other_than_the_one_supplied() {
        // Given a token one daemon signed
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());

        // When it is verified against a different daemon's public key
        let refusal =
            SessionTokenVerifier::verify(&token, &the_second_key().verifying_key(), now());

        // Then it is refused — a caller that resolved the wrong key is told so, not handed claims
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    #[test]
    fn verify_rejects_a_token_whose_expiry_has_passed() {
        // Given a token minted an hour before it is presented, with a five-minute life
        let issued_at = now() - Duration::from_secs(3600);
        let token = a_signer_for(the_first_key()).mint_kind_with_issued_at(
            &an_operator(),
            TokenKind::Access,
            issued_at,
            SESSION_TOKEN_TTL,
        );

        // When it is verified
        let refusal = SessionTokenVerifier::verify(&token, &the_first_key().verifying_key(), now());

        // Then it is expired
        assert_eq!(refusal.map(|_| ()), Err(SessionTokenError::Expired));
    }

    #[test]
    fn the_key_id_of_a_token_is_readable_without_verifying_it() {
        // Given a token whose signature has been replaced with another key's
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let forgery = a_signer_for(the_second_key()).mint_access(&an_operator());
        let spliced = format!(
            "{}.{}",
            payload_segment(&token),
            signature_segment(&forgery)
        );

        // When its key id is read
        let named = SessionTokenVerifier::key_id_of(&spliced);

        // Then the id is still legible — it is what tells a verifier which key to fetch, and the
        // token is trusted only once that key verifies it
        assert_eq!(named, Ok(KeyId::of(&the_first_key().verifying_key())));
    }

    #[test]
    fn a_key_id_identifies_one_key_and_distinguishes_it_from_another() {
        // Given two daemons' public keys
        let first = the_first_key().verifying_key();
        let second = the_second_key().verifying_key();

        // Then each key's id is stable across derivations, and no two keys share one
        let (first_again, first_id, second_id) =
            (KeyId::of(&first), KeyId::of(&first), KeyId::of(&second));
        assert_eq!(
            (first_again == first_id, first_id == second_id),
            (true, false)
        );
    }

    #[test]
    fn a_payload_without_a_kind_is_refused_as_malformed() {
        // Given a correctly signed `v2` token whose payload carries no `kind` — which no `v2`
        // signer ever writes
        let key = the_first_key();
        let payload = serde_json::json!({
            "kid": KeyId::of(&key.verifying_key()),
            "id": 1,
            "login": "operator",
            "avatar_url": "",
            "name": "operator",
            "iat": 0,
            "exp": u64::MAX,
        });
        let signing_input = format!("v2.{}", URL_SAFE_NO_PAD.encode(payload.to_string()));
        let signature = key.sign(signing_input.as_bytes());
        let token = format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        );

        // When it is verified under the key that signed it
        let refusal = SessionTokenVerifier::verify(&token, &key.verifying_key(), now());

        // Then it is refused for its shape rather than read as an access token
        assert_eq!(refusal.map(|_| ()), Err(SessionTokenError::Malformed));
    }

    #[test]
    fn a_well_formed_token_of_an_unknown_version_is_an_unsupported_version() {
        // Given a genuine token relabelled as a future format
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let relabelled = token.replacen("v2.", "v3.", 1);

        // When it is verified
        let refusal =
            SessionTokenVerifier::verify(&relabelled, &the_first_key().verifying_key(), now());

        // Then the version, not the signature, is what refuses it
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::UnsupportedVersion)
        );
    }

    #[test]
    fn a_token_is_valid_through_its_expiry_second_and_expired_the_second_after() {
        // Given a token issued at a fixed instant for five minutes
        let issued_at = UNIX_EPOCH + Duration::from_secs(1_000);
        let token = a_signer_for(the_first_key()).mint_kind_with_issued_at(
            &an_operator(),
            TokenKind::Access,
            issued_at,
            SESSION_TOKEN_TTL,
        );
        let key = the_first_key().verifying_key();
        let exp = issued_at + SESSION_TOKEN_TTL;

        // When it is verified at its expiry second, and one second later
        let at_exp = SessionTokenVerifier::verify(&token, &key, exp).map(|_| ());
        let after =
            SessionTokenVerifier::verify(&token, &key, exp + Duration::from_secs(1)).map(|_| ());

        // Then `exp` is the last second it is accepted
        assert_eq!((at_exp, after), (Ok(()), Err(SessionTokenError::Expired)));
    }

    #[test]
    fn a_refresh_token_is_distinguishable_from_an_access_token() {
        // Given one signer minting both credentials for one operator
        let signer = a_signer_for(the_first_key());

        // When each is verified
        let access = the_kind_of(&signer.mint_access(&an_operator()));
        let refresh = the_kind_of(&signer.mint_refresh(&an_operator()));

        // Then the two roles stay separate: an access token cannot mint, a refresh token cannot
        // authenticate an RPC, and the kind is what enforces it
        assert_eq!((access, refresh), (TokenKind::Access, TokenKind::Refresh));
    }

    #[test]
    fn a_malformed_token_is_refused_as_malformed() {
        // Given something that is not a token at all
        let refusal =
            SessionTokenVerifier::verify("not-a-token", &the_first_key().verifying_key(), now());

        // Then it is refused for its shape, before any key is consulted
        assert_eq!(refusal.map(|_| ()), Err(SessionTokenError::Malformed));
    }

    #[test]
    fn verify_rejects_a_token_with_a_tampered_signature() {
        // Given a valid token whose signature has had one bit flipped
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let tampered = with_tampered_signature(&token);

        // When it is verified
        let refusal =
            SessionTokenVerifier::verify(&tampered, &the_first_key().verifying_key(), now());

        // Then the signature check is what refuses it
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    #[test]
    fn a_minted_token_carries_the_identity_and_lifetime_it_was_minted_with() {
        // Given a signer and the operator it mints for
        let signer = a_signer_for(the_first_key());

        // When a token with a five-minute life is minted and verified
        let token = signer.mint_with_issued_at(&an_operator(), now(), Duration::from_secs(300));
        let claims = SessionTokenVerifier::verify(&token, &the_first_key().verifying_key(), now())
            .expect("a freshly minted token verifies");

        // Then the operator comes back intact, valid for exactly the requested window
        assert_eq!(
            (
                claims.user().login,
                claims.user().id,
                claims.exp - claims.iat
            ),
            (THE_LOGIN.to_string(), an_operator().id, 300)
        );
    }

    #[test]
    fn an_access_token_lives_five_minutes_and_a_refresh_token_seven_days() {
        // Given one signer minting both credentials
        let signer = a_signer_for(the_first_key());

        // When each is minted and verified
        let lifetime = |token: &str| {
            let claims = SessionTokenVerifier::verify(
                token,
                &the_first_key().verifying_key(),
                SystemTime::now(),
            )
            .expect("a freshly minted token verifies");
            claims.exp - claims.iat
        };

        // Then the access token is short-lived and the refresh token outlives it by a week
        assert_eq!(
            (
                lifetime(&signer.mint_access(&an_operator())),
                lifetime(&signer.mint_refresh(&an_operator()))
            ),
            (5 * 60, 7 * 24 * 60 * 60)
        );
    }

    #[test]
    fn a_key_id_read_off_the_wire_must_be_exactly_the_shape_a_key_produces() {
        // Given a genuine key id, and two strings that only resemble one
        let genuine = KeyId::of(&the_first_key().verifying_key());
        let too_short = &genuine.as_str()[..10];
        let not_base64url = "!!!!!!!!!!!!!!!!!!!!!!";

        // When each is parsed
        let parsed = [genuine.as_str(), too_short, not_base64url].map(KeyId::parse);

        // Then only the genuine one is an id — a looser parse would let one key be named two ways
        assert_eq!(
            parsed,
            [
                Ok(genuine.clone()),
                Err(SessionTokenError::Malformed),
                Err(SessionTokenError::Malformed)
            ]
        );
    }

    #[test]
    fn an_agent_token_carries_the_agent_principal_and_a_user_token_carries_none() {
        // Given one signer minting a user's access token and an agent's token under that user
        let signer = a_signer_for(the_first_key());
        let user = signer.mint_access(&an_operator());
        let agent = signer.mint_agent(&an_operator(), Duration::from_secs(600), "s-agent");

        // When each is verified
        let principal_of = |token: &str| {
            SessionTokenVerifier::verify(token, &the_first_key().verifying_key(), now())
                .expect("a freshly minted token verifies")
                .principal
        };

        // Then only the agent's says so; both still name the user and authenticate an RPC
        assert_eq!(
            (principal_of(&user), principal_of(&agent)),
            (None, Some(TokenPrincipal::Agent))
        );
        assert_eq!(the_kind_of(&agent), TokenKind::Access);
    }

    #[test]
    fn an_agent_token_names_the_session_it_was_minted_for_and_a_user_token_names_none() {
        // Given
        let signer = a_signer_for(the_first_key());
        let user = signer.mint_access(&an_operator());
        let agent = signer.mint_agent(&an_operator(), Duration::from_secs(600), "s-agent");

        // When
        let session_of = |token: &str| {
            SessionTokenVerifier::verify(token, &the_first_key().verifying_key(), now())
                .expect("a freshly minted token verifies")
                .session_id
        };

        // Then
        assert_eq!(
            (session_of(&user), session_of(&agent)),
            (None, Some("s-agent".to_string()))
        );
    }

    #[test]
    fn a_token_minted_before_principals_existed_reads_as_a_user_token() {
        // Given a genuinely signed payload in the shape every signer wrote before this claim existed
        let key = the_first_key();
        let payload = format!(
            r#"{{"kid":"{}","id":1,"login":"operator","avatar_url":"","name":"operator","iat":0,"exp":9999999999,"kind":"access"}}"#,
            KeyId::of(&key.verifying_key())
        );
        let token = signed(&key, &payload);

        // When it is verified
        let claims = SessionTokenVerifier::verify(&token, &key.verifying_key(), now());

        // Then it is accepted as the user token it always was
        assert_eq!(
            claims.map(|claims| (claims.login, claims.principal)),
            Ok((THE_LOGIN.to_string(), None))
        );
    }

    #[test]
    fn a_user_token_rewritten_to_claim_the_agent_principal_is_refused() {
        // Given a user's genuine token whose payload is rewritten to claim the agent principal
        let token = a_signer_for(the_first_key()).mint_access(&an_operator());
        let mut claims: serde_json::Value = serde_json::from_slice(
            &URL_SAFE_NO_PAD
                .decode(payload_segment(&token).trim_start_matches("v2."))
                .expect("a minted payload is base64url"),
        )
        .expect("a minted payload is JSON");
        claims["principal"] = serde_json::json!("agent");
        let rewritten = format!(
            "v2.{}.{}",
            URL_SAFE_NO_PAD.encode(claims.to_string()),
            signature_segment(&token)
        );

        // When it is verified
        let refusal =
            SessionTokenVerifier::verify(&rewritten, &the_first_key().verifying_key(), now());

        // Then the signature, which covers the principal, refuses it
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::InvalidSignature)
        );
    }

    /// `payload` signed by `key` in the `v2` shape, exactly as a signer lays a token out.
    fn signed(key: &SigningKey, payload: &str) -> String {
        let signing_input = format!("v2.{}", URL_SAFE_NO_PAD.encode(payload));
        let signature = key.sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        )
    }

    /// Flip one bit of the *decoded* signature and re-encode it.
    ///
    /// Tampering with a base64url character instead is not a signature change at all when the
    /// character is the last one: a 64-byte signature leaves four must-be-zero bits there, so most
    /// substitutions yield a non-canonical encoding that fails to *decode* — `Malformed`, not
    /// `InvalidSignature` — depending on what the untampered signature happened to end in. Working
    /// on the bytes makes the tampering the only thing that differs, on every run.
    fn with_tampered_signature(token: &str) -> String {
        let mut signature = URL_SAFE_NO_PAD
            .decode(signature_segment(token))
            .expect("a minted token's signature is base64url");
        signature[0] ^= 0x01;
        format!(
            "{}.{}",
            payload_segment(token),
            URL_SAFE_NO_PAD.encode(signature)
        )
    }

    fn the_kind_of(token: &str) -> TokenKind {
        SessionTokenVerifier::verify(token, &the_first_key().verifying_key(), now())
            .expect("a freshly minted token verifies")
            .kind
    }

    /// A token in the retired `v1` shape — `v1.<payload>.<32-byte HMAC tag>` — as a browser that
    /// signed in before the cutover still holds one.
    fn a_v1_token() -> String {
        let payload = URL_SAFE_NO_PAD.encode(
            r#"{"id":1,"login":"operator","avatar_url":"","name":"operator","iat":0,"exp":9999999999,"kind":"access"}"#,
        );
        let tag = URL_SAFE_NO_PAD.encode([0x5au8; 32]);
        format!("v1.{payload}.{tag}")
    }

    /// The payload half of a token — `v2.<payload>` — which is what the signature covers.
    fn payload_segment(token: &str) -> String {
        token
            .rsplit_once('.')
            .expect("a token has three segments")
            .0
            .to_string()
    }

    fn signature_segment(token: &str) -> String {
        token
            .rsplit_once('.')
            .expect("a token has three segments")
            .1
            .to_string()
    }

    fn a_signer_for(key: SigningKey) -> SessionTokenSigner {
        SessionTokenSigner::new(key)
    }

    /// Fixed key material, so a failure names a behaviour rather than a seed.
    fn the_first_key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn the_second_key() -> SigningKey {
        SigningKey::from_bytes(&[9u8; 32])
    }

    fn an_operator() -> GitHubUser {
        GitHubUser {
            id: 1,
            login: THE_LOGIN.to_string(),
            avatar_url: String::new(),
            name: THE_LOGIN.to_string(),
        }
    }

    /// The clock tokens are verified against. The real one, because `mint_access` and
    /// `mint_refresh` stamp the real one — a fixed instant would drift past their expiry.
    fn now() -> SystemTime {
        SystemTime::now()
    }
}
