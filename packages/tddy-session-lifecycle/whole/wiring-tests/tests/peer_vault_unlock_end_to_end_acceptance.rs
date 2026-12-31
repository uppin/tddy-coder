//! Acceptance (`#vault-prompt` 5/5), end to end across two daemons: the operator works on the daemon
//! that serves their UI (`workstation`); a session they start runs on a peer (`mantas-udoo-ros`)
//! whose credential vault is locked. The start's vault prompt (`#vault-prompt` 3/5) and, later, the
//! session's agent's `github-token` prompt (this node) are raised on the peer, relayed to the serving
//! daemon's operator prompt store (`#vault-prompt` 4/5), answered there from this machine, and
//! reach the peer encrypted under its published key — and each call on the peer proceeds.
//!
//! Real where the secrets are: the peer's `SessionVaults` (on a hand-driven clock, so its open vault
//! can idle out), its askpass endpoint and keypair, both daemons' `HostServiceImpl`, the serving
//! daemon's host-key pins and its common room. Only the room's transport is in memory: it hands a
//! forwarded `StreamHostPrompts` / `AnswerHostPrompt` to the peer's service, as LiveKit would.
//! The start itself is the start's vault gate as `start_here_body` runs it on the peer
//! ([`settle_the_start_vault`]); forwarding the `StartSession` call to the peer is
//! `StreamStartSession`'s, covered by its own suites.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant as StdInstant};

use async_trait::async_trait;
use futures_util::{Stream, StreamExt};
use pretty_assertions::assert_eq;
use prost::Message;
use tddy_accounts_records::{META_SUBJECT, META_SUBJECT_ID, PROVIDER_GITHUB};
use tddy_agent_launch::session_acting_identity::SessionAccountAccess;
use tddy_agent_launch::session_vault_settle::SessionVaultSettle;
use tddy_agent_launch::start_vault_unlock::{settle_the_start_vault, StartVault};
use tddy_core::toolcall::GithubCredentialHandler;
use tddy_credentials::{
    AccountId, Clock, CredentialRecord, ProviderId, SecretString, SessionVaults, UnlockThrottle,
    VaultState, FIRST_VERSION,
};
use tddy_daemon_extensions::PeerForwarder;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::peer_forwarding::CommonRoom;
use tddy_daemon_kernel::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_host_service::askpass::AskpassEndpoint;
use tddy_host_service::host_key_pins::HostKeyPins;
use tddy_host_service::host_keypair::FileHostKeypair;
use tddy_host_service::host_prompts::InMemoryHostPromptRegistry;
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};
use tddy_host_service::service::HostServiceImpl;
use tddy_host_service::test_util::{test_config, TEST_USER};
use tddy_projects::project_storage::AccountAssignment;
use tddy_rpc::{Request, RequestMetadata, Status};
use tddy_service_interface::proto::host::{
    AnswerHostPromptRequest, HostPromptOperation, HostService, StreamHostPromptsRequest,
};
use tddy_service_interface::proto::operator_prompts::operator_prompt_update::Update;
use tddy_service_interface::proto::operator_prompts::{
    AnswerOperatorPromptRequest, OperatorPrompt, OperatorPromptService, OperatorPromptUpdate,
    StreamOperatorPromptsRequest,
};
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tempfile::TempDir;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const OWNER: &str = TEST_USER;
const OWNER_TOKEN: &str = "owner-session-token";
const THIS_DAEMON: &str = "workstation";
const PEER: &str = "mantas-udoo-ros";
const THE_PASSPHRASE: &str = "correct horse battery staple";
const SESSION: &str = "fix-login-on-udoo";
const THE_ACCOUNT: &str = "acct-ada";
const THE_TOKEN: &str = "gho_the_projects_account";
const IDLE_LIFETIME: Duration = Duration::from_secs(60 * 60);
const A_START: Duration = Duration::from_secs(300);
const AN_UPDATE: Duration = Duration::from_secs(10);

fn callers() -> (SessionUserResolver, SessionCallerResolver) {
    let logins: SessionUserResolver =
        Arc::new(|token: &str| (token == OWNER_TOKEN).then(|| OWNER.to_string()));
    let callers: SessionCallerResolver = Arc::new(|token: &str| {
        (token == OWNER_TOKEN).then(|| SessionCaller {
            login: OWNER.to_string(),
            principal: CallerPrincipal::Operator,
        })
    });
    (logins, callers)
}

fn config_of(instance_id: &str) -> DaemonConfig {
    let mut config = test_config();
    config.daemon_instance_id = Some(instance_id.to_string());
    config
}

#[derive(Clone)]
struct AHandDrivenClock {
    start: StdInstant,
    advanced_secs: Arc<AtomicU64>,
}

impl AHandDrivenClock {
    fn new() -> Self {
        Self {
            start: StdInstant::now(),
            advanced_secs: Arc::new(AtomicU64::new(0)),
        }
    }
    fn as_clock(&self) -> Clock {
        let this = self.clone();
        Arc::new(move || {
            this.start + Duration::from_secs(this.advanced_secs.load(Ordering::SeqCst))
        })
    }
    fn advance(&self, by: Duration) {
        self.advanced_secs.fetch_add(by.as_secs(), Ordering::SeqCst);
    }
}

// -- the peer -------------------------------------------------------------------------------------

/// The peer: its owner's vault (created, then restarted: locked), its prompts and keypair, its
/// host service, and the settle and askpass endpoint its sessions ask through.
struct ThePeer {
    vaults: Arc<SessionVaults>,
    clock: AHandDrivenClock,
    throttle: Arc<UnlockThrottle>,
    endpoint: Arc<AskpassEndpoint>,
    settle: SessionVaultSettle,
    service: Arc<HostServiceImpl>,
    _storage: TempDir,
    _dir: TempDir,
}

fn the_peer_whose_vault_is_locked() -> ThePeer {
    let storage = TempDir::new().unwrap();
    let dir = TempDir::new().unwrap();
    let before_restart =
        SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), storage.path());
    before_restart
        .retain(
            OWNER,
            CredentialRecord {
                provider: ProviderId::new(PROVIDER_GITHUB),
                account: AccountId::new(THE_ACCOUNT),
                label: "ada's account".to_string(),
                secret: SecretString::new(THE_TOKEN),
                metadata: BTreeMap::from([
                    (META_SUBJECT_ID.to_string(), "101".to_string()),
                    (META_SUBJECT.to_string(), "ada".to_string()),
                ]),
                updated_at: 1_700_000_000,
                version: FIRST_VERSION,
            },
        )
        .unwrap();
    before_restart
        .create(OWNER, &SecretString::new(THE_PASSPHRASE))
        .unwrap();
    let clock = AHandDrivenClock::new();
    let vaults = Arc::new(
        SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), storage.path())
            .with_clock(clock.as_clock())
            .with_idle_lifetime(Some(IDLE_LIFETIME)),
    );
    assert_eq!(vaults.state(OWNER), VaultState::Locked);
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let keypair = Arc::new(FileHostKeypair::with_fs(
        dir.path().join("keys"),
        tddy_fs_testing::disk_fs(),
    ));
    let endpoint = Arc::new(AskpassEndpoint::new(prompts.clone(), keypair.clone()));
    let throttle = Arc::new(UnlockThrottle::default());
    let settle = SessionVaultSettle::new(
        vaults.clone(),
        throttle.clone(),
        PEER,
        Some(endpoint.clone()),
    );
    let (logins, callers) = callers();
    let service = HostServiceImpl::new(
        config_of(PEER),
        dir.path(),
        logins,
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(prompts)
    .with_host_keypair(keypair);
    ThePeer {
        vaults,
        clock,
        throttle,
        endpoint,
        settle,
        service: Arc::new(service),
        _storage: storage,
        _dir: dir,
    }
}

impl ThePeer {
    /// The start of [`SESSION`], forwarded here, settling its owner's vault as the start does.
    async fn starts_the_session(&self) -> Result<(), Status> {
        let (tx, _events) = tokio::sync::mpsc::unbounded_channel();
        settle_the_start_vault(
            StartVault {
                vaults: self.vaults.as_ref(),
                throttle: self.throttle.as_ref(),
                daemon_label: PEER,
            },
            &StartSessionRequest::default(),
            Some(OWNER),
            Some(self.endpoint.as_ref()),
            &AttachmentProgressSink::streaming(tx),
            &CancellationToken::new(),
            tokio::time::Instant::now() + A_START,
        )
        .await
    }

    /// The GitHub-token handler the session's agent is launched with.
    fn the_sessions_github_credential(&self) -> Arc<dyn GithubCredentialHandler> {
        SessionAccountAccess::for_subject(
            &tddy_fs_testing::disk_fs(),
            Some(self.vaults.clone()),
            OWNER,
        )
        .with_vault_settle(self.settle.clone())
        .session_identity(
            SESSION,
            Some(&[AccountAssignment {
                provider: PROVIDER_GITHUB.to_string(),
                account_id: THE_ACCOUNT.to_string(),
            }]),
        )
        .github_credential
        .expect("a session of a project with an account gets a GitHub credential")
    }

    fn the_vault_idles_out(&self) {
        self.clock.advance(IDLE_LIFETIME);
        self.vaults.evict_idle();
        assert_eq!(self.vaults.state(OWNER), VaultState::Locked);
    }
}

// -- the room and the serving daemon --------------------------------------------------------------

/// The common room as the serving daemon sees it: the peer, reached in memory.
struct TheCommonRoom {
    peer: Arc<HostServiceImpl>,
}

#[async_trait]
impl PeerForwarder for TheCommonRoom {
    async fn is_connected(&self) -> bool {
        true
    }

    async fn call_unary(
        &self,
        peer_id: &str,
        _service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        assert_eq!(
            (peer_id, method),
            (PEER, "AnswerHostPrompt"),
            "an unexpected forward"
        );
        let request = AnswerHostPromptRequest::decode(body.as_slice()).expect("an answer");
        let answered = self
            .peer
            .answer_host_prompt(Request::direct(request))
            .await?;
        Ok(answered.into_inner().encode_to_vec())
    }

    async fn call_server_stream(
        &self,
        peer_id: &str,
        _service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        assert_eq!(
            (peer_id, method),
            (PEER, "StreamHostPrompts"),
            "an unexpected forward"
        );
        let request = StreamHostPromptsRequest::decode(body.as_slice()).expect("a feed request");
        let mut events = self
            .peer
            .stream_host_prompts(Request::direct(request))
            .await?
            .into_inner();
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            while let Some(event) = events.next().await {
                if tx.send(event.map(|e| e.encode_to_vec())).await.is_err() {
                    break;
                }
            }
        });
        Ok(rx)
    }
}

struct ThePeerIsOnline;

#[async_trait]
impl EligibleDaemonSource for ThePeerIsOnline {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        vec![EligibleDaemonInfo {
            instance_id: DaemonInstanceId(PEER.to_string()),
            label: PEER.to_string(),
        }]
    }
}

struct TheServingDaemon {
    service: HostServiceImpl,
    _dir: TempDir,
}

fn the_serving_daemon_reaching(peer: &ThePeer) -> TheServingDaemon {
    let dir = TempDir::new().unwrap();
    let config = config_of(THIS_DAEMON);
    let (logins, callers) = callers();
    let room: Arc<dyn PeerForwarder> = Arc::new(TheCommonRoom {
        peer: Arc::clone(&peer.service),
    });
    let service = HostServiceImpl::new(
        config.clone(),
        dir.path(),
        logins,
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(Arc::new(InMemoryHostPromptRegistry::new()))
    .with_host_key_pins(Arc::new(HostKeyPins::with_fs(
        dir.path(),
        tddy_fs_testing::disk_fs(),
    )))
    .with_eligible_daemon_source(Arc::new(ThePeerIsOnline))
    .with_common_room(CommonRoom::new(room, &config));
    TheServingDaemon { service, _dir: dir }
}

fn from_this_machine() -> RequestMetadata {
    RequestMetadata::over_http_from("127.0.0.1:51234".parse::<SocketAddr>().unwrap(), false)
}

impl TheServingDaemon {
    async fn the_owners_feed(
        &self,
    ) -> impl Stream<Item = Result<OperatorPromptUpdate, Status>> + Unpin {
        self.service
            .stream_operator_prompts(Request::with_metadata(
                StreamOperatorPromptsRequest {
                    session_token: OWNER_TOKEN.to_string(),
                },
                from_this_machine(),
            ))
            .await
            .expect("the owner reads their own prompts")
            .into_inner()
    }

    /// The owner waits for the next prompt on `feed` and types the vault's passphrase into it.
    async fn the_owner_unlocks_when_asked(
        &self,
        feed: &mut (impl Stream<Item = Result<OperatorPromptUpdate, Status>> + Unpin),
    ) -> OperatorPrompt {
        let prompt = tokio::time::timeout(AN_UPDATE, async {
            loop {
                let update = feed
                    .next()
                    .await
                    .expect("the feed stays open")
                    .expect("an update");
                if let Some(Update::Issued(prompt)) = update.update {
                    return prompt;
                }
            }
        })
        .await
        .expect("the peer's vault prompt reached this daemon's store");
        let answer = self
            .service
            .answer_operator_prompt(Request::with_metadata(
                AnswerOperatorPromptRequest {
                    session_token: OWNER_TOKEN.to_string(),
                    daemon_instance_id: prompt.daemon_instance_id.clone(),
                    prompt_id: prompt.prompt_id.clone(),
                    answer: THE_PASSPHRASE.as_bytes().to_vec(),
                },
                from_this_machine(),
            ))
            .await
            .expect("an answer from this machine is taken")
            .into_inner();
        assert!(answer.accepted, "{}", answer.rejection_reason);
        prompt
    }
}

#[tokio::test]
async fn a_start_forwarded_to_a_peer_with_a_locked_vault_is_unlocked_from_the_local_store() {
    // Given a peer whose owner's vault is locked, and the daemon serving the owner's UI reaching it
    let peer = the_peer_whose_vault_is_locked();
    let here = the_serving_daemon_reaching(&peer);
    let mut feed = here.the_owners_feed().await;

    // When a session starts on the peer, and the owner unlocks from this daemon's store
    let (started, start_prompt) = tokio::join!(
        peer.starts_the_session(),
        here.the_owner_unlocks_when_asked(&mut feed),
    );
    let opened_by_the_start = peer.vaults.state(OWNER);
    // … and later, the peer's vault having idled out, the session's agent asks for its GitHub token
    let credential = peer.the_sessions_github_credential();
    peer.the_vault_idles_out();
    let (token, agent_prompt) = tokio::join!(
        credential.github_token(),
        here.the_owner_unlocks_when_asked(&mut feed),
    );

    // Then both prompts were the peer's, shown here, each about what it held up; the start went on
    // with the peer's vault open, and the agent got the project account's token
    assert_eq!(
        (
            started.map_err(|status| status.message().to_string()),
            opened_by_the_start,
            start_prompt.daemon_instance_id.as_str(),
            HostPromptOperation::try_from(start_prompt.operation),
            token,
            agent_prompt.daemon_instance_id.as_str(),
            HostPromptOperation::try_from(agent_prompt.operation),
            agent_prompt.session_id.as_str(),
        ),
        (
            Ok(()),
            VaultState::Open,
            PEER,
            Ok(HostPromptOperation::VaultSessionStart),
            Ok(THE_TOKEN.to_string()),
            PEER,
            Ok(HostPromptOperation::VaultAgentGithub),
            SESSION,
        )
    );
}
