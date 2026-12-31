//! The one value a daemon signs and verifies session tokens with.

use std::sync::Arc;

use tddy_github_session_token::{SessionTokenSigner, TokenKind};

use crate::key_directory::KeyDirectory;
use crate::verifier::DirectorySessionTokenVerifier;

/// Maps a session token to the login it authenticates, if it does.
pub type LoginResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Everything a daemon signs and verifies session tokens with: its own signer, and a verifier for
/// every daemon's tokens, its own included.
///
/// One value, built once per daemon, so the login flow, the local-socket mint and a split
/// session's agent credential all sign with the same key the fleet was told about.
#[derive(Clone)]
pub struct SessionTokens {
    signer: SessionTokenSigner,
    verifier: Arc<DirectorySessionTokenVerifier>,
}

impl SessionTokens {
    /// The verifier takes the signer's own public half, so the two cannot hold different keys.
    pub fn new(signer: SessionTokenSigner, directory: Arc<dyn KeyDirectory>) -> Self {
        let verifier = Arc::new(DirectorySessionTokenVerifier::new(
            signer.verifying_key(),
            directory,
        ));
        Self { signer, verifier }
    }

    /// Signs with this daemon's own key.
    pub fn signer(&self) -> &SessionTokenSigner {
        &self.signer
    }

    /// Verifies this daemon's tokens and every peer's the directory can resolve.
    pub fn verifier(&self) -> &Arc<DirectorySessionTokenVerifier> {
        &self.verifier
    }

    /// Verify the token's signature/expiry under the key it names and extract the login. Only
    /// access-kind tokens authenticate an RPC — a long-lived refresh token is rejected here so it
    /// cannot be used as an RPC credential.
    pub fn login_resolver(&self) -> LoginResolver {
        let verifier = Arc::clone(self.verifier());
        Arc::new(move |token: &str| {
            verifier
                .verify_now(token)
                .ok()
                .filter(|c| c.kind == TokenKind::Access)
                .map(|c| c.login)
        })
    }
}

#[cfg(test)]
mod tests {
    use tddy_github_session_token::{Ed25519SigningKey, GitHubUser};

    use super::*;
    use crate::key_directory::StandaloneKeyDirectory;

    #[test]
    fn the_login_resolver_authenticates_an_access_token() {
        // Given a daemon and an access token its own key signed
        let daemon = a_daemon(1);
        let token = daemon.signer().mint_access(&an_operator());

        // When the login resolver resolves it
        let login = (daemon.login_resolver())(&token);

        // Then it names the token's login
        assert_eq!(login.as_deref(), Some("operator"));
    }

    #[test]
    fn the_login_resolver_refuses_a_refresh_token() {
        // Given a daemon and a refresh token its own key signed
        let daemon = a_daemon(1);
        let token = daemon.signer().mint_refresh(&an_operator());

        // When the login resolver resolves it
        let login = (daemon.login_resolver())(&token);

        // Then a refresh token is no RPC credential
        assert_eq!(login, None);
    }

    #[test]
    fn the_login_resolver_refuses_a_token_of_an_unknown_key() {
        // Given a token signed by a daemon this one knows nothing of
        let token = a_daemon(2).signer().mint_access(&an_operator());

        // When the login resolver resolves it
        let login = (a_daemon(1).login_resolver())(&token);

        // Then it authenticates nobody
        assert_eq!(login, None);
    }

    fn a_daemon(seed: u8) -> SessionTokens {
        SessionTokens::new(
            SessionTokenSigner::new(Ed25519SigningKey::from_bytes(&[seed; 32])),
            Arc::new(StandaloneKeyDirectory),
        )
    }

    fn an_operator() -> GitHubUser {
        GitHubUser {
            id: 1,
            login: "operator".to_string(),
            avatar_url: String::new(),
            name: "operator".to_string(),
        }
    }
}
