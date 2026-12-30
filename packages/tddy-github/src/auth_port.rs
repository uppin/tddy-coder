//! The implementation of the GitHub auth port ([`tddy_github_api::api::auth_port`]): the real
//! and stub providers and the `AuthServiceImpl` construction the daemon's auth wiring injects
//! through that port, so the wiring names no provider or service type of this crate.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_credentials_api::api::CredentialVaultPorts;
use tddy_github_api::api::auth_port::{GitHubAuthPort, GitHubProviderChoice};
use tddy_github_api::api::auth_service::LoginAdmission;
use tddy_github_api::api::provider::{DeviceLoginPoll, DeviceLoginStart, GitHubOAuthProvider};
use tddy_github_session_token::{GitHubUser, SessionTokenAuthority, SessionTokenSigner};
use tddy_rpc::ServiceEntry;
use tddy_service_interface::proto::auth::AuthServiceServer;

use crate::auth_service::AuthServiceImpl;
use crate::real::RealGitHubProvider;
use crate::stub::StubGitHubProvider;

/// The GitHub auth port as this crate implements it: real providers against GitHub, the
/// in-memory stub, and the auth service built on either.
pub struct RealGitHubAuthPort;

impl GitHubAuthPort for RealGitHubAuthPort {
    fn provider(
        &self,
        choice: GitHubProviderChoice<'_>,
        redirect_uri: &str,
    ) -> Arc<dyn GitHubOAuthProvider> {
        match choice {
            GitHubProviderChoice::Stub {
                client_id,
                stub_codes,
            } => {
                let stub = StubGitHubProvider::new_with_callback(redirect_uri, client_id);
                if let Some(codes) = stub_codes {
                    stub.register_code_mappings(codes);
                }
                Arc::new(stub)
            }
            GitHubProviderChoice::Confidential { client_id, secret } => {
                Arc::new(RealGitHubProvider::new(client_id, secret, redirect_uri))
            }
            GitHubProviderChoice::Public { client_id } => {
                Arc::new(RealGitHubProvider::new_public(client_id))
            }
        }
    }

    fn public_provider(&self, client_id: &str) -> Arc<dyn GitHubOAuthProvider> {
        Arc::new(RealGitHubProvider::new_public(client_id))
    }

    fn auth_service_entry(
        &self,
        provider: Arc<dyn GitHubOAuthProvider>,
        signer: SessionTokenSigner,
        authority: Arc<dyn SessionTokenAuthority>,
        vaults: Option<CredentialVaultPorts>,
        admission: Option<Arc<dyn LoginAdmission>>,
        vaults_without_passphrase: bool,
    ) -> ServiceEntry {
        let service = AuthServiceImpl::new_signed(BoxedProvider(provider), signer, authority);
        let service = if vaults_without_passphrase {
            service.with_vaults_without_passphrase()
        } else {
            service
        };
        let service = match admission {
            Some(admission) => service.with_login_admission(admission),
            None => service,
        };
        let server = AuthServiceServer::new(match vaults {
            Some(ports) => service.with_credential_vaults(ports),
            None => service,
        });
        ServiceEntry {
            name: "auth.AuthService",
            service: Arc::new(server) as Arc<dyn tddy_rpc::RpcService>,
        }
    }
}

/// A boxed provider as a concrete one, so the generic `AuthServiceImpl` can hold the
/// `Arc<dyn GitHubOAuthProvider>` the port hands out.
struct BoxedProvider(Arc<dyn GitHubOAuthProvider>);

#[async_trait]
impl GitHubOAuthProvider for BoxedProvider {
    fn authorize_url(&self) -> Result<(String, String), String> {
        self.0.authorize_url()
    }

    async fn exchange_code(&self, code: &str, state: &str) -> Result<(String, GitHubUser), String> {
        self.0.exchange_code(code, state).await
    }

    async fn start_device_login(&self) -> Result<DeviceLoginStart, String> {
        self.0.start_device_login().await
    }

    async fn poll_device_login(&self, device_code: &str) -> Result<DeviceLoginPoll, String> {
        self.0.poll_device_login(device_code).await
    }

    fn issues_usable_access_token(&self) -> bool {
        self.0.issues_usable_access_token()
    }
}
