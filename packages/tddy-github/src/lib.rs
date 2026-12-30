// The interface: the `tddy_github_api` crate, built from the `api/` directory beside this file.
// The implementation depends on it and re-exports it.
pub use tddy_github_api::api;

// The session-token library beside this crate: the v2 token format, signer, verifier and claims.
pub use tddy_github_session_token::{
    GitHubUser, KeyId, SessionClaims, SessionTokenAuthority, SessionTokenError, SessionTokenSigner,
    SessionTokenVerifier, TokenKind, TokenPrincipal, AGENT_TOKEN_TTL, REFRESH_TOKEN_TTL,
    SESSION_TOKEN_TTL,
};

pub mod auth_port;
pub mod auth_service;
pub mod check_runs;
pub mod conditional;
pub mod gh_stack;
pub mod github_rest_common;
pub mod pr_api;
pub mod pr_json;
pub mod provider;
pub mod real;
pub mod session_token_v2;
pub mod stacks;
pub mod stub;
pub mod trunk_feed;
pub mod user_api;

pub use auth_port::RealGitHubAuthPort;
pub use auth_service::{
    AuthServiceImpl, LoginAdmission, AVATAR_URL_METADATA, FREE_WRONG_PASSPHRASES,
    GITHUB_ID_METADATA, GITHUB_PROVIDER,
};
pub use provider::{DeviceLoginPoll, DeviceLoginStart, GitHubOAuthProvider};
pub use real::RealGitHubProvider;
pub use stub::StubGitHubProvider;
