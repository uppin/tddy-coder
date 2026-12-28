//! The minting side of the `v2` token format.

use std::time::{Duration, SystemTime};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};

use crate::claims::{
    GitHubUser, SessionClaims, TokenKind, TokenPrincipal, REFRESH_TOKEN_TTL, SESSION_TOKEN_TTL,
    TOKEN_VERSION,
};
use crate::key::KeyId;
use crate::verifier::unix_seconds;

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
