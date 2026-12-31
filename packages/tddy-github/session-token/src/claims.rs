//! The values a session token carries: the GitHub identity, the credential kinds and
//! principals, the lifetimes, and the `v2` claims themselves.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::key::KeyId;

/// Domain model for a GitHub user (not proto — converted in the auth service).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubUser {
    pub id: u64,
    pub login: String,
    pub avatar_url: String,
    pub name: String,
}

/// Version prefix / first token segment. A `v1` token presented to a `v2` verifier is
/// [`crate::SessionTokenError::UnsupportedVersion`], never a signature failure — the distinction
/// is what makes a rollout diagnosable.
pub const TOKEN_VERSION: &str = "v2";

/// Lifetime of a freshly minted session token. Short by design: the web client refreshes well
/// before expiry (the auth service's `RefreshSession`), and a leaked token is only valid for this
/// window.
pub const SESSION_TOKEN_TTL: Duration = Duration::from_secs(5 * 60);

/// Lifetime of a session agent's own token ([`crate::SessionTokenSigner::mint_agent`]), at spawn
/// and at every renewal. An agent holds no refresh token: its `tddy-tools --mcp` renews this one
/// over the daemon socket before it runs out (`tddy_daemon_auth_session_tokens::SessionTokens::renew_agent`), so
/// a session that outlives one TTL keeps its tools.
pub const AGENT_TOKEN_TTL: Duration = Duration::from_secs(86_400);

/// Lifetime of a freshly minted refresh token. Long by design and slid forward on every refresh:
/// an actively-used session never has to re-login, while a device untouched for this long does.
/// The refresh token is never sent on normal RPCs — it is used only to mint access tokens.
pub const REFRESH_TOKEN_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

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
    /// `Some` only on a token minted for an agent ([`crate::SessionTokenSigner::mint_agent`]).
    /// Omitted from a user's token, so a user token is byte-for-byte what it was before this claim
    /// existed, and a token minted before it existed reads as the user's it was. A verifier that
    /// predates it ignores it and reads an agent's token as the user's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal: Option<TokenPrincipal>,
    /// The session an agent's token was minted for ([`crate::SessionTokenSigner::mint_agent`]):
    /// the session whose standing role decides what the agent may ask for. Omitted from a user's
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
