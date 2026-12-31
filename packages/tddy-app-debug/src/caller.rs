//! Who is calling: the login and OS user a session token resolves to, and whether the token
//! carries the agent principal.
//!
//! The daemon's per-RPC resolver ignores the principal (feature doc
//! `docs/ft/coder/app-debug-tools.md`, § Open technical debt), so the app debug tools read it
//! themselves, from the signed claims.

use async_trait::async_trait;

/// Whose authority a token carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Principal {
    /// The operator's own token, as a signed-in dashboard holds it.
    User,
    /// A session's agent: the token was minted for `session_id`.
    Agent { session_id: String },
}

/// A resolved caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub login: String,
    pub os_user: String,
    pub principal: Principal,
}

impl Caller {
    /// True for a token carrying the agent principal.
    #[must_use]
    pub fn is_agent(&self) -> bool {
        matches!(self.principal, Principal::Agent { .. })
    }

    /// `agent` or `user` — how the audit record names the principal.
    #[must_use]
    pub fn principal_as_str(&self) -> &'static str {
        match self.principal {
            Principal::User => "user",
            Principal::Agent { .. } => "agent",
        }
    }
}

/// Resolves a session token to its caller; `None` for a token that does not verify or whose login
/// maps to no OS user.
#[async_trait]
pub trait CallerResolver: Send + Sync {
    async fn resolve(&self, session_token: &str) -> Option<Caller>;
}

/// The production resolver: verifies the token with the daemon's own keys, reads its signed
/// principal and session, and maps its login through the daemon's user mapping.
pub struct TokenCallerResolver {
    tokens: tddy_daemon_auth_session_tokens::SessionTokens,
    users: tddy_daemon_kernel_config::LiveUsers,
}

impl TokenCallerResolver {
    #[must_use]
    pub fn new(
        tokens: tddy_daemon_auth_session_tokens::SessionTokens,
        users: tddy_daemon_kernel_config::LiveUsers,
    ) -> Self {
        Self { tokens, users }
    }
}

#[async_trait]
impl CallerResolver for TokenCallerResolver {
    async fn resolve(&self, session_token: &str) -> Option<Caller> {
        let claims = match self.tokens.verifier().verify(session_token).await {
            Ok(claims) => claims,
            Err(e) => {
                log::debug!("app debug tools: the session token does not verify: {e}");
                return None;
            }
        };
        // A refresh token mints access tokens; it never authenticates an RPC.
        if claims.kind != tddy_github_session_token::TokenKind::Access {
            log::debug!("app debug tools: a refresh token is not an RPC credential");
            return None;
        }
        let principal = match claims.principal {
            None => Principal::User,
            Some(tddy_github_session_token::TokenPrincipal::Agent) => {
                let session_id = claims.session_id.clone()?;
                Principal::Agent { session_id }
            }
            // A relay token is a daemon's, never a person's and never an agent's.
            Some(tddy_github_session_token::TokenPrincipal::Relay) => {
                log::debug!("app debug tools: a relay token is not a caller");
                return None;
            }
        };
        let os_user = self.users.os_user_for_github(&claims.login)?;
        Some(Caller {
            login: claims.login,
            os_user,
            principal,
        })
    }
}
