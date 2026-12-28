//! The OAuth surface lives in the crate's interface, [`tddy_github_api::api::provider`]; the
//! session token's GitHub user lives in the session-token library beside it. This path is kept so
//! existing callers keep working.

pub use tddy_github_api::api::provider::{DeviceLoginPoll, DeviceLoginStart, GitHubOAuthProvider};
pub use tddy_github_session_token::GitHubUser;
