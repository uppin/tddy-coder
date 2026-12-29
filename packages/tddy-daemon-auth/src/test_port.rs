//! A test double for the GitHub auth port: a provider that completes no flow and an entry
//! that serves nothing. Unit tests that only resolve session tokens inject it; suites that
//! drive a real sign-in live in the wiring tests, on the real port.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_credentials_api::api::CredentialVaultPorts;
use tddy_github_api::api::{
    GitHubAuthPort, GitHubOAuthProvider, GitHubProviderChoice, GitHubUser, LoginAdmission,
    SessionTokenAuthority, SessionTokenSigner,
};
use tddy_rpc::{RpcMessage, RpcResult, ServiceEntry, Status};

pub(crate) struct TestGitHubAuthPort;

struct NoProvider;

#[async_trait]
impl GitHubOAuthProvider for NoProvider {
    fn authorize_url(&self) -> Result<(String, String), String> {
        Err("the test double serves no redirect flow".to_string())
    }

    async fn exchange_code(
        &self,
        _code: &str,
        _state: &str,
    ) -> Result<(String, GitHubUser), String> {
        Err("the test double completes no sign-in".to_string())
    }

    async fn start_device_login(
        &self,
    ) -> Result<tddy_github_api::api::provider::DeviceLoginStart, String> {
        Err("the test double serves no device flow".to_string())
    }

    async fn poll_device_login(
        &self,
        _device_code: &str,
    ) -> Result<tddy_github_api::api::provider::DeviceLoginPoll, String> {
        Err("the test double serves no device flow".to_string())
    }

    fn issues_usable_access_token(&self) -> bool {
        false
    }
}

struct NoService;

#[async_trait]
impl tddy_rpc::RpcService for NoService {
    async fn handle_rpc(&self, _service: &str, _method: &str, _message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Err(Status::unimplemented(
            "the test double serves no auth service",
        )))
    }
}

impl GitHubAuthPort for TestGitHubAuthPort {
    fn provider(
        &self,
        _choice: GitHubProviderChoice<'_>,
        _redirect_uri: &str,
    ) -> Arc<dyn GitHubOAuthProvider> {
        Arc::new(NoProvider)
    }

    fn public_provider(&self, _client_id: &str) -> Arc<dyn GitHubOAuthProvider> {
        Arc::new(NoProvider)
    }

    fn auth_service_entry(
        &self,
        _provider: Arc<dyn GitHubOAuthProvider>,
        _signer: SessionTokenSigner,
        _authority: Arc<dyn SessionTokenAuthority>,
        _vaults: Option<CredentialVaultPorts>,
        _admission: Option<Arc<dyn LoginAdmission>>,
        _vaults_without_passphrase: bool,
    ) -> ServiceEntry {
        ServiceEntry {
            name: "auth.AuthService",
            service: Arc::new(NoService),
        }
    }
}
