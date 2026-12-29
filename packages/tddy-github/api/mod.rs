//! What a caller of the GitHub surface needs without the REST client, the `gh` calls or the auth
//! service: the pull-request values and traits, the registered-stack values, the conditional-read
//! values and trait, the trunk-feed values and traits, the OAuth provider and the device-login
//! types, the login-admission seam, the REST constants, and the pure parsers that build those
//! values from GitHub's answers.
//!
//! The REST client (the `curl` transport), the conditional-read transports, the `gh` calls, the
//! stub and real providers and the auth service stay in the implementation; `tddy-github`
//! re-exports this interface at `tddy_github::api` and at every old module path.

pub mod auth_port;
pub mod auth_service;
pub mod check_runs;
pub mod conditional;
pub mod github_rest_common;
pub mod pr_api;
pub mod pr_json;
pub mod provider;
pub mod stacks;
pub mod trunk_feed;

// The session-token values a caller of this interface names — the user a token is for, the
// signer and verifier, the claim kinds and principals, and the token lifetimes — live in the
// session-token library beside this crate, which this interface depends on; they are
// re-exported here so naming one needs no implementation edge.
pub use tddy_github_session_token::{
    GitHubUser, KeyId, SessionClaims, SessionTokenAuthority, SessionTokenError, SessionTokenSigner,
    SessionTokenVerifier, TokenKind, TokenPrincipal, AGENT_TOKEN_TTL, REFRESH_TOKEN_TTL,
    SESSION_TOKEN_TTL,
};

/// The session-token library itself, under the path the implementation's callers already use.
pub use tddy_github_session_token as session_token_v2;

pub use auth_port::{GitHubAuthPort, GitHubProviderChoice};
pub use auth_service::{LoginAdmission, GITHUB_PROVIDER};
pub use provider::GitHubOAuthProvider;
