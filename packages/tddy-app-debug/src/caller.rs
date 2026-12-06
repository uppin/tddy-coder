//! Who is calling: the login and OS user a session token resolves to, and whether the token
//! carries the agent principal.
//!
//! The daemon's per-RPC resolver ignores the principal (`docs/dev/1-WIP/2026-12-06-app-debug-tools.md`
//! § Technical Debt 1), so the app debug tools read it themselves, from the signed claims.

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
    tokens: tddy_daemon_auth::SessionTokens,
    users: tddy_daemon_kernel::config::LiveUsers,
}

impl TokenCallerResolver {
    #[must_use]
    pub fn new(
        tokens: tddy_daemon_auth::SessionTokens,
        users: tddy_daemon_kernel::config::LiveUsers,
    ) -> Self {
        Self { tokens, users }
    }
}

#[async_trait]
impl CallerResolver for TokenCallerResolver {
    async fn resolve(&self, session_token: &str) -> Option<Caller> {
        let _ = (&self.tokens, &self.users, session_token);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement TokenCallerResolver::resolve")
    }
}
