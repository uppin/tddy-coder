//! What a daemon signs and verifies session tokens with.
//!
//! [`SessionTokens`] is the daemon's own signer and a verifier over every daemon's tokens. Verifying
//! a token a *peer* minted needs that peer's public key, which is a lookup this crate deliberately
//! does not perform: [`KeyDirectory`] is a **port**, implemented by whoever owns a transport the
//! fleet can publish on.

mod agent_token_renewal;
mod key_directory;
mod tokens;
mod verifier;

pub use agent_token_renewal::{AgentTokenRenewalRefusal, RenewedAgentToken};
pub use key_directory::{KeyDirectory, StandaloneKeyDirectory};
pub use tokens::SessionTokens;
pub use verifier::DirectorySessionTokenVerifier;

/// The log target every record about the daemon's identity boundary goes out under — signing,
/// verification, the key file and `auth_storage` — so an operator filters for one string, and the
/// crates that wire the boundary (`tddy-daemon`'s runtime) log under the same one.
pub const AUTH_LOG_TARGET: &str = "tddy_daemon::auth";
