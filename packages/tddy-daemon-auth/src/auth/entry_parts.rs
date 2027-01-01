use crate::auth::github_provider_kind;
use crate::auth::GitHubProviderKind;
use crate::auth::LiveKitTokenServiceImpl;
use std::sync::Arc;
use tddy_credentials_api::api::CredentialVaultPorts;
use tddy_daemon_auth_session_tokens::SessionTokens;
use tddy_daemon_extensions::RoomTokenMinter;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_config::{DaemonConfig, GitHubConfig};
use tddy_github_api::api::{GitHubAuthPort, GitHubProviderChoice, LoginAdmission};
use tddy_rpc::ServiceEntry;
use tddy_service_interface::proto::auth::LiveKitTokenServiceServer;

pub(super) fn provider_auth_entry(
    github: &GitHubConfig,
    redirect_uri: &str,
    tokens: &SessionTokens,
    vaults: Option<CredentialVaultPorts>,
    admission: Option<Arc<dyn LoginAdmission>>,
    github_port: &dyn GitHubAuthPort,
) -> Option<ServiceEntry> {
    let (choice, without_passphrase) = match github_provider_kind(github)? {
        GitHubProviderKind::Stub => {
            let client_id = github.client_id.as_deref().unwrap_or("stub-client-id");
            // Validated at startup (`crate::dev_vault`), so read as given here.
            let without_passphrase = github.dev_vault_without_passphrase == Some(true);
            (
                GitHubProviderChoice::Stub {
                    client_id,
                    stub_codes: github.stub_codes.as_deref(),
                },
                without_passphrase,
            )
        }
        // Two configurations, neither a fallback for the other. With a secret this is a
        // confidential client and serves the redirect flow exactly as it always has. Without one
        // it is a public client — the shape a desktop install ships in, since a secret inside a
        // downloadable application is public the day it ships — and signs in by the device flow,
        // which authenticates with the client id alone.
        GitHubProviderKind::Confidential { client_id, secret } => (
            GitHubProviderChoice::Confidential { client_id, secret },
            false,
        ),
        GitHubProviderKind::Public { client_id } => {
            (GitHubProviderChoice::Public { client_id }, false)
        }
    };
    let provider = github_port.provider(choice, redirect_uri);
    Some(github_port.auth_service_entry(
        provider,
        tokens.signer().clone(),
        Arc::clone(tokens.verifier()) as Arc<dyn tddy_github_api::api::SessionTokenAuthority>,
        vaults,
        admission,
        without_passphrase,
    ))
}

pub(crate) fn livekit_token_service_entry(
    config: &DaemonConfig,
    minter: Arc<dyn RoomTokenMinter + 'static>,
    user_resolver: &SessionUserResolver,
) -> ServiceEntry {
    ServiceEntry {
        name: "auth.LiveKitTokenService",
        service: Arc::new(LiveKitTokenServiceServer::new(
            LiveKitTokenServiceImpl::new(user_resolver.clone(), Arc::new(config.clone()), minter),
        )) as Arc<dyn tddy_rpc::RpcService>,
    }
}
