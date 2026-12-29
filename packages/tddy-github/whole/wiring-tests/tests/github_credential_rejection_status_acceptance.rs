//! Acceptance: `GetAuthStatus` tells the dashboard when GitHub has stopped accepting the signed-in
//! person's GitHub token, and stops saying so once they sign in again.
//!
//! The incident: GitHub answered 401 "Bad credentials" to every call made with `uppin`'s retained
//! token, and nothing in the UI said so — the operator found out by asking.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md (D1, D2)
//! PRD: docs/ft/daemon/session-auth.md (§ A GitHub token GitHub no longer accepts)

use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use ed25519_dalek::{SigningKey, VerifyingKey};

use tddy_credentials::{
    CredentialVaultPorts, CredentialVaults, SecretString, SessionVaults, UnlockThrottle,
};
use tddy_github::provider::{DeviceLoginPoll, DeviceLoginStart, GitHubOAuthProvider, GitHubUser};
use tddy_github::{
    AuthServiceImpl, SessionClaims, SessionTokenAuthority, SessionTokenError, SessionTokenSigner,
    SessionTokenVerifier,
};
use tddy_rpc::Request;
use tddy_service_interface::proto::auth::{
    AuthService, ExchangeCodeRequest, GetAuthStatusRequest, GetAuthStatusResponse,
    GitHubCredentialState,
};

const OPERATOR: &str = "uppin";
const BAD_CREDENTIALS: &str =
    "GitHub API GET https://api.github.com/repos/o/r/pulls/1 returned HTTP 401: Bad credentials";

/// Completes the OAuth exchange offline with a token the provider declares usable.
struct SignsInTheOperator;

#[async_trait]
impl GitHubOAuthProvider for SignsInTheOperator {
    fn authorize_url(&self) -> Result<(String, String), String> {
        Ok((
            "https://github.com/login/oauth/authorize".into(),
            "s".into(),
        ))
    }

    async fn exchange_code(
        &self,
        _code: &str,
        _state: &str,
    ) -> Result<(String, GitHubUser), String> {
        Ok(("gho_fresh".to_string(), the_operator()))
    }

    async fn start_device_login(&self) -> Result<DeviceLoginStart, String> {
        unimplemented!("this fake authenticates by code exchange")
    }

    async fn poll_device_login(&self, _device_code: &str) -> Result<DeviceLoginPoll, String> {
        unimplemented!("this fake authenticates by code exchange")
    }

    fn issues_usable_access_token(&self) -> bool {
        true
    }
}

fn the_operator() -> GitHubUser {
    GitHubUser {
        id: 7,
        login: OPERATOR.to_string(),
        avatar_url: "https://example.com/a.png".to_string(),
        name: "Operator".to_string(),
    }
}

/// Verifies tokens under the one key the service signs with.
struct TrustsItsOwnKey(VerifyingKey);

#[async_trait]
impl SessionTokenAuthority for TrustsItsOwnKey {
    async fn verify(&self, token: &str) -> Result<SessionClaims, SessionTokenError> {
        SessionTokenVerifier::verify(token, &self.0, SystemTime::now())
    }
}

struct Daemon {
    _storage: tempfile::TempDir,
    vaults: Arc<SessionVaults>,
    service: AuthServiceImpl<SignsInTheOperator>,
    signer: SessionTokenSigner,
}

/// A daemon whose operator has signed in and opened their vault.
fn a_daemon_with_the_operator_signed_in() -> Daemon {
    let storage = tempfile::tempdir().expect("a temporary directory");
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        storage.path(),
    ));
    let key = SigningKey::from_bytes(&[9u8; 32]);
    let service = AuthServiceImpl::new_signed(
        SignsInTheOperator,
        SessionTokenSigner::new(key.clone()),
        Arc::new(TrustsItsOwnKey(key.verifying_key())),
    )
    .with_credential_vaults(CredentialVaultPorts {
        vaults: Arc::clone(&vaults) as Arc<dyn CredentialVaults>,
        unlock_throttle: Arc::new(UnlockThrottle::default()),
    });
    Daemon {
        _storage: storage,
        vaults,
        service,
        signer: SessionTokenSigner::new(key),
    }
}

impl Daemon {
    async fn auth_status(&self) -> GetAuthStatusResponse {
        self.service
            .get_auth_status(Request::direct(GetAuthStatusRequest {
                session_token: self.signer.mint_access(&the_operator()),
            }))
            .await
            .expect("GetAuthStatus answers")
            .into_inner()
    }

    async fn sign_in_again(&self) {
        self.service
            .exchange_code(Request::direct(ExchangeCodeRequest {
                code: "code".to_string(),
                state: "s".to_string(),
            }))
            .await
            .expect("the sign-in completes");
    }
}

/// The operator's first sign-in, then their first passphrase — the vault is open.
async fn signed_in_with_an_open_vault(daemon: &Daemon) {
    daemon.sign_in_again().await;
    daemon
        .vaults
        .create(OPERATOR, &SecretString::new("correct horse battery staple"))
        .expect("a first passphrase creates the vault");
}

#[tokio::test]
async fn a_healthy_login_reports_its_github_credential_ok() {
    // Given a signed-in operator whose token GitHub has never refused
    let daemon = a_daemon_with_the_operator_signed_in();
    signed_in_with_an_open_vault(&daemon).await;

    // When the dashboard asks for the auth status
    let status = daemon.auth_status().await;

    // Then the credential is reported OK, with no problem text
    assert_eq!(
        status.github_credential_state(),
        GitHubCredentialState::GithubCredentialStateOk
    );
    assert_eq!(status.github_credential_problem, "");
}

#[tokio::test]
async fn a_token_github_answered_401_is_reported_rejected_with_githubs_answer() {
    // Given GitHub answered 401 to a call made with the operator's token
    let daemon = a_daemon_with_the_operator_signed_in();
    signed_in_with_an_open_vault(&daemon).await;
    daemon
        .vaults
        .record_github_rejection(OPERATOR, BAD_CREDENTIALS);

    // When the dashboard asks for the auth status
    let status = daemon.auth_status().await;

    // Then it is told to ask the operator to sign in again, and why
    assert!(status.authenticated);
    assert_eq!(
        status.github_credential_state(),
        GitHubCredentialState::GithubCredentialStateRejected
    );
    assert_eq!(status.github_credential_problem, BAD_CREDENTIALS);
}

#[tokio::test]
async fn signing_in_again_clears_the_rejected_state() {
    // Given the operator's token was rejected
    let daemon = a_daemon_with_the_operator_signed_in();
    signed_in_with_an_open_vault(&daemon).await;
    daemon
        .vaults
        .record_github_rejection(OPERATOR, BAD_CREDENTIALS);

    // When they sign in again
    daemon.sign_in_again().await;

    // Then the dashboard no longer shows the warning
    let status = daemon.auth_status().await;
    assert_eq!(
        status.github_credential_state(),
        GitHubCredentialState::GithubCredentialStateOk
    );
    assert_eq!(status.github_credential_problem, "");
}
