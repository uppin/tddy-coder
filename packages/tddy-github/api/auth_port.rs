//! The builder/provider port through which a daemon's auth wiring obtains the GitHub
//! providers and the `auth.AuthService` entry built on them, without depending on the
//! `tddy-github` implementation. The real and stub providers and `AuthServiceImpl`
//! stay in `tddy-github`, which implements this port; wiring injects that implementation.

use std::sync::Arc;

use tddy_credentials_api::api::CredentialVaultPorts;
use tddy_github_session_token::{SessionTokenAuthority, SessionTokenSigner};
use tddy_rpc::ServiceEntry;

use crate::api::auth_service::LoginAdmission;
use crate::api::provider::GitHubOAuthProvider;

/// Which GitHub provider a daemon's `github:` block makes it register. The daemon's auth
/// wiring reads this decision off its own config; the port only builds what it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubProviderChoice<'a> {
    /// `stub: true`: the in-memory stub, with any `code:login` mappings to register.
    Stub {
        client_id: &'a str,
        stub_codes: Option<&'a str>,
    },
    /// `client_id` and `client_secret`: a confidential client serving the redirect flow.
    Confidential { client_id: &'a str, secret: &'a str },
    /// `client_id` with no `client_secret`: a public client serving the device flow.
    Public { client_id: &'a str },
}

/// Builds the GitHub providers and the auth service on them. Implemented by `tddy-github`;
/// injected by the program's wiring into the daemon's auth builders.
pub trait GitHubAuthPort: Send + Sync {
    /// The provider for `choice`, calling back at `redirect_uri`.
    fn provider(
        &self,
        choice: GitHubProviderChoice<'_>,
        redirect_uri: &str,
    ) -> Arc<dyn GitHubOAuthProvider>;

    /// A public-client provider for `client_id` — the device-flow half an account link
    /// drives, sharing nothing with a login but the OAuth App.
    fn public_provider(&self, client_id: &str) -> Arc<dyn GitHubOAuthProvider>;

    /// Wrap `provider` in the `auth.AuthService` RPC entry that mints with `signer` and
    /// verifies presented tokens through `authority`.
    ///
    /// `vaults`, when present, is where each real login's GitHub access token is sealed;
    /// `admission`, when present, is asked about every completed login before a session is
    /// minted for it; `vaults_without_passphrase` is the development exclusion, honoured
    /// only for a provider whose access tokens are synthetic.
    fn auth_service_entry(
        &self,
        provider: Arc<dyn GitHubOAuthProvider>,
        signer: SessionTokenSigner,
        authority: Arc<dyn SessionTokenAuthority>,
        vaults: Option<CredentialVaultPorts>,
        admission: Option<Arc<dyn LoginAdmission>>,
        vaults_without_passphrase: bool,
    ) -> ServiceEntry;
}
