//! Stand-ins for what the daemon reaches GitHub through: a trunk watch that reads nothing, and a
//! sign-in port that completes no sign-in. For suites that assert subscriptions, refusals or
//! session tokens, never anything read from GitHub.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_credentials_api::api::CredentialVaultPorts;
use tddy_github_api::api::conditional::{
    ConditionalAnswer, ConditionalRead, ConditionalTransports, GithubReadError,
};
use tddy_github_api::api::pr_api::{CheckRun, PrDetail};
use tddy_github_api::api::stacks::GithubStack;
use tddy_github_api::api::trunk_feed::{
    Conditional, GhApi, RepoSlug, TokenSource, TrunkCommit, TrunkFeed, TrunkReadError,
};
use tddy_github_api::api::{
    GitHubAuthPort, GitHubOAuthProvider, GitHubProviderChoice, GitHubUser, LoginAdmission,
    SessionTokenAuthority, SessionTokenSigner,
};
use tddy_github_inbox_api::api::{
    Cached, EventKind, GithubInboxFeed, GithubInboxReads, InboxError, InboxSubscription, PrCommit,
    PrConversation, RepoReaders, StackWatchGuard, StepReport,
};
use tddy_rpc::{RpcMessage, RpcResult, ServiceEntry, Status};

use crate::connection_service::TrunkGithub;

const NEVER_READ: &str = "the test double reads no GitHub";

fn never_read<T>() -> Result<T, InboxError> {
    Err(InboxError::Unavailable(NEVER_READ.to_string()))
}

/// What a trunk watch reaches GitHub through, when a suite reads nothing from it: an inbox and
/// transports that refuse every read.
#[must_use]
pub fn a_github_never_read() -> TrunkGithub {
    TrunkGithub {
        inbox_over: Box::new(|_readers: Arc<dyn RepoReaders>| {
            Arc::new(AnUnreadInbox) as Arc<dyn GithubInboxFeed>
        }),
        transports: Arc::new(UnreadTransports),
    }
}

struct AnUnreadInbox;

#[async_trait]
impl GithubInboxReads for AnUnreadInbox {
    fn subscribe(&self, _repo: &RepoSlug, _kinds: &[EventKind]) -> InboxSubscription {
        let (_sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        InboxSubscription::new(receiver)
    }

    async fn pr(&self, _repo: &RepoSlug, _number: u64) -> Result<Cached<PrDetail>, InboxError> {
        never_read()
    }

    async fn pr_for_head(
        &self,
        _repo: &RepoSlug,
        _branch: &str,
    ) -> Result<Cached<Option<PrDetail>>, InboxError> {
        never_read()
    }

    fn peek_pr_for_head(
        &self,
        _repo: &RepoSlug,
        _branch: &str,
    ) -> Option<Cached<Option<PrDetail>>> {
        None
    }

    async fn checks_at(
        &self,
        _repo: &RepoSlug,
        _sha: &str,
    ) -> Result<Cached<Vec<CheckRun>>, InboxError> {
        never_read()
    }

    async fn conversation(
        &self,
        _repo: &RepoSlug,
        _number: u64,
    ) -> Result<Cached<PrConversation>, InboxError> {
        never_read()
    }

    async fn pr_commits(
        &self,
        _repo: &RepoSlug,
        _number: u64,
        _head_sha: &str,
    ) -> Result<Cached<Vec<PrCommit>>, InboxError> {
        never_read()
    }

    async fn stack(
        &self,
        _repo: &RepoSlug,
        _number: u64,
    ) -> Result<Cached<GithubStack>, InboxError> {
        never_read()
    }

    fn watch_stack(&self, _repo: &RepoSlug, _number: u64, _now_unix_ms: u64) -> StackWatchGuard {
        Box::new(())
    }
}

#[async_trait]
impl GithubInboxFeed for AnUnreadInbox {
    async fn step(&self, _now_unix_ms: u64) -> StepReport {
        StepReport::default()
    }

    fn trunk_feed(self: Arc<Self>) -> Arc<dyn TrunkFeed> {
        Arc::new(AnUnreadTrunk)
    }
}

struct AnUnreadTrunk;

#[async_trait]
impl TrunkFeed for AnUnreadTrunk {
    async fn newest_commits(
        &self,
        _repo: &RepoSlug,
        _branch: &str,
        _etag: Option<&str>,
    ) -> Result<Conditional<Vec<TrunkCommit>>, TrunkReadError> {
        Err(TrunkReadError(NEVER_READ.to_string()))
    }
}

struct UnreadTransports;

impl ConditionalTransports for UnreadTransports {
    fn over_rest(&self, _token: TokenSource) -> Arc<dyn ConditionalRead> {
        Arc::new(AnUnreadTransport)
    }

    fn over_gh(&self, _gh: Arc<dyn GhApi>) -> Arc<dyn ConditionalRead> {
        Arc::new(AnUnreadTransport)
    }
}

struct AnUnreadTransport;

#[async_trait]
impl ConditionalRead for AnUnreadTransport {
    async fn get(
        &self,
        _path: &str,
        _if_none_match: Option<&str>,
    ) -> Result<ConditionalAnswer, GithubReadError> {
        Err(GithubReadError {
            status: None,
            message: NEVER_READ.to_string(),
            retry_after_s: None,
            rate_limit: None,
        })
    }
}

/// A GitHub auth port that completes no sign-in and serves no auth RPC, for a host that only
/// resolves session tokens.
pub struct NoSignInGitHub;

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

struct NoAuthService;

#[async_trait]
impl tddy_rpc::RpcService for NoAuthService {
    async fn handle_rpc(&self, _service: &str, _method: &str, _message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Err(Status::unimplemented(
            "the test double serves no auth service",
        )))
    }
}

impl GitHubAuthPort for NoSignInGitHub {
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
            service: Arc::new(NoAuthService),
        }
    }
}
