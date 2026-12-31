//! Acceptance (`#vault-prompt` 5/5): a running session's agent asks for its GitHub token while the
//! owner's credential vault is locked — the vault idled out since the start, or the start met it
//! locked — and the call asks the owner for the vault passphrase in the session's inbox and waits.
//!
//! Real where the vault and the prompt are: a [`SessionVaults`] over a temporary `auth_storage`, on
//! a hand-driven clock so the owner's open vault can idle out; the daemon's one [`UnlockThrottle`];
//! the in-memory prompt registry with the real askpass endpoint raising the prompt; the operator
//! prompt store (`OperatorPromptService`, `#vault-prompt` 2/5) the owner reads and answers through
//! from this machine. The token is asked of the real handler a session is launched with
//! (`SessionIdentity::github_credential`), as the agent's `tddy-tools github-token` asks it over the
//! session's toolcall socket.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{FutureExt, Stream, StreamExt};
use pretty_assertions::assert_eq;
use tddy_accounts::DaemonVaultGate;
use tddy_accounts_records::{META_SUBJECT, META_SUBJECT_ID, PROVIDER_GITHUB};
use tddy_agent_launch::session_acting_identity::SessionAccountAccess;
use tddy_agent_launch::session_vault_settle::SessionVaultSettle;
use tddy_core::toolcall::GithubCredentialHandler;
use tddy_credentials::{
    AccountId, Clock, CredentialRecord, ProviderId, SecretString, SessionVaults, UnlockThrottle,
    VaultState, FIRST_VERSION,
};
use tddy_daemon_kernel::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_host_service::askpass::AskpassEndpoint;
use tddy_host_service::host_keypair::FileHostKeypair;
use tddy_host_service::host_prompts::{HostPromptRegistry, InMemoryHostPromptRegistry};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::service::HostServiceImpl;
use tddy_host_service::test_util::{test_config, TEST_USER};
use tddy_projects::project_storage::AccountAssignment;
use tddy_rpc::{Request, RequestMetadata, Status};
use tddy_service_interface::proto::host::{HostPromptKind, HostPromptOperation};
use tddy_service_interface::proto::operator_prompts::operator_prompt_update::Update;
use tddy_service_interface::proto::operator_prompts::{
    AnswerOperatorPromptRequest, DeclineOperatorPromptRequest, OperatorPrompt,
    OperatorPromptService, OperatorPromptUpdate, StreamOperatorPromptsRequest,
};
use tempfile::TempDir;

/// What the operator calls this daemon.
const DAEMON_LABEL: &str = "workstation";
/// The vault's owner: the GitHub user the session runs for.
const OWNER: &str = TEST_USER;
const OWNER_TOKEN: &str = "owner-session-token";
const THE_PASSPHRASE: &str = "correct horse battery staple";
/// The running session whose agent asks.
const SESSION: &str = "fix-login";
/// The project's GitHub account, and the token the owner's vault holds for it.
const THE_ACCOUNT: &str = "acct-ada";
const THE_TOKEN: &str = "gho_the_projects_account";
/// How long an open vault stays open unused, on this daemon.
const IDLE_LIFETIME: Duration = Duration::from_secs(60 * 60);
/// How long a test waits for the feed to show something before calling it missing.
const AN_UPDATE: Duration = Duration::from_secs(5);

// -- the daemon ----------------------------------------------------------------------------------

/// A clock the test moves by hand, so an open vault can idle out.
#[derive(Clone)]
struct AHandDrivenClock {
    start: Instant,
    advanced_secs: Arc<AtomicU64>,
}

impl AHandDrivenClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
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

struct ADaemon {
    vaults: Arc<SessionVaults>,
    /// The daemon's one unlock throttle, shared with `UnlockVault`.
    throttle: Arc<UnlockThrottle>,
    clock: AHandDrivenClock,
    prompts: Arc<InMemoryHostPromptRegistry>,
    settle: SessionVaultSettle,
    service: HostServiceImpl,
    _storage: TempDir,
    _keys: TempDir,
    _host: TempDir,
}

fn the_projects_account_record() -> CredentialRecord {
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
    }
}

/// The project's assignment: its GitHub account is [`THE_ACCOUNT`], from the owner's vault.
fn the_projects_accounts() -> Vec<AccountAssignment> {
    vec![AccountAssignment {
        provider: PROVIDER_GITHUB.to_string(),
        account_id: THE_ACCOUNT.to_string(),
    }]
}

/// A daemon whose owner just created their vault (open), holding the project's account.
fn a_daemon_whose_vault_is_open() -> ADaemon {
    let storage = TempDir::new().unwrap();
    let keys = TempDir::new().unwrap();
    let host = TempDir::new().unwrap();
    let clock = AHandDrivenClock::new();
    let vaults = Arc::new(
        SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), storage.path())
            .with_clock(clock.as_clock())
            .with_idle_lifetime(Some(IDLE_LIFETIME)),
    );
    vaults.retain(OWNER, the_projects_account_record()).unwrap();
    vaults
        .create(OWNER, &SecretString::new(THE_PASSPHRASE))
        .unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let endpoint = AskpassEndpoint::new(
        prompts.clone(),
        Arc::new(FileHostKeypair::with_fs(
            keys.path(),
            tddy_fs_testing::disk_fs(),
        )),
    );
    let throttle = Arc::new(UnlockThrottle::default());
    let gate = DaemonVaultGate::new(vaults.clone(), throttle.clone(), DAEMON_LABEL);
    let settle = SessionVaultSettle::new(Arc::new(gate), Some(Arc::new(endpoint)));
    let callers: SessionCallerResolver = Arc::new(|token: &str| {
        (token == OWNER_TOKEN).then(|| SessionCaller {
            login: OWNER.to_string(),
            principal: CallerPrincipal::Operator,
        })
    });
    let logins: SessionUserResolver =
        Arc::new(|token: &str| (token == OWNER_TOKEN).then(|| OWNER.to_string()));
    let service = HostServiceImpl::new(
        test_config(),
        host.path(),
        logins,
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(prompts.clone());
    assert_eq!(vaults.state(OWNER), VaultState::Open);
    ADaemon {
        vaults,
        throttle,
        clock,
        prompts,
        settle,
        service,
        _storage: storage,
        _keys: keys,
        _host: host,
    }
}

fn from_this_machine() -> RequestMetadata {
    RequestMetadata::over_http_from("127.0.0.1:51234".parse::<SocketAddr>().unwrap(), false)
}

impl ADaemon {
    /// Nothing used the owner's vault for its idle lifetime: the sweep closed it.
    fn the_vault_idles_out(&self) {
        self.clock.advance(IDLE_LIFETIME);
        self.vaults.evict_idle();
        assert_eq!(self.vaults.state(OWNER), VaultState::Locked);
    }

    /// The GitHub-token handler [`SESSION`] is launched with, its account resolved now.
    fn the_sessions_github_credential(&self) -> Arc<dyn GithubCredentialHandler> {
        self.the_github_credential_of(SESSION)
    }

    /// The GitHub-token handler the owner's session `session_id` is launched with.
    fn the_github_credential_of(&self, session_id: &str) -> Arc<dyn GithubCredentialHandler> {
        SessionAccountAccess::for_subject(
            &tddy_fs_testing::disk_fs(),
            Some(self.vaults.clone()),
            OWNER,
        )
        .with_vault_settle(self.settle.clone())
        .session_identity(session_id, Some(&the_projects_accounts()))
        .github_credential
        .expect("a session of a project with an account gets a GitHub credential")
    }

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

    async fn the_owner_answers(&self, prompt: &OperatorPrompt, passphrase: &str) -> (bool, String) {
        let response = self
            .service
            .answer_operator_prompt(Request::with_metadata(
                AnswerOperatorPromptRequest {
                    session_token: OWNER_TOKEN.to_string(),
                    daemon_instance_id: prompt.daemon_instance_id.clone(),
                    prompt_id: prompt.prompt_id.clone(),
                    answer: passphrase.as_bytes().to_vec(),
                },
                from_this_machine(),
            ))
            .await
            .expect("an answer from this machine is taken")
            .into_inner();
        (response.accepted, response.rejection_reason)
    }

    async fn the_owner_declines(&self, prompt: &OperatorPrompt) {
        self.service
            .decline_operator_prompt(Request::with_metadata(
                DeclineOperatorPromptRequest {
                    session_token: OWNER_TOKEN.to_string(),
                    daemon_instance_id: prompt.daemon_instance_id.clone(),
                    prompt_id: prompt.prompt_id.clone(),
                },
                from_this_machine(),
            ))
            .await
            .expect("the owner may decline their own prompt");
    }

    fn waiting_on_the_owner(&self) -> usize {
        self.prompts.pending(OWNER, now_unix_ms()).len()
    }
}

/// The next prompt the feed issues, skipping resolutions.
async fn the_next_prompt(
    feed: &mut (impl Stream<Item = Result<OperatorPromptUpdate, Status>> + Unpin),
) -> OperatorPrompt {
    tokio::time::timeout(AN_UPDATE, async {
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
    .expect("the call raised a vault prompt")
}

/// What the agent's call answered, within [`AN_UPDATE`] of the owner acting.
async fn what_the_agent_got(
    call: tokio::task::JoinHandle<Result<String, String>>,
) -> Result<String, String> {
    tokio::time::timeout(AN_UPDATE, call)
        .await
        .expect("the call ends once the owner acted")
        .expect("the call does not panic")
}

// -- tests ----------------------------------------------------------------------------------------

#[tokio::test]
async fn an_agents_github_token_on_a_locked_vault_raises_one_prompt_naming_the_session() {
    // Given a session started on an open vault, which has since idled out
    let daemon = a_daemon_whose_vault_is_open();
    let credential = daemon.the_sessions_github_credential();
    daemon.the_vault_idles_out();
    let mut feed = daemon.the_owners_feed().await;

    // When the session's agent asks for its GitHub token
    let call = tokio::spawn(async move { credential.github_token().await });
    let prompt = the_next_prompt(&mut feed).await;

    // Then the owner is asked once, for this daemon's vault, in that session's inbox, about the
    // agent's GitHub call — and the call is still waiting
    assert_eq!(
        (
            HostPromptKind::try_from(prompt.kind).unwrap(),
            HostPromptOperation::try_from(prompt.operation).unwrap(),
            prompt.session_id.as_str(),
            prompt.subject.contains(OWNER) && prompt.subject.contains(DAEMON_LABEL),
            daemon.waiting_on_the_owner(),
            call.is_finished(),
        ),
        (
            HostPromptKind::VaultPassphrase,
            HostPromptOperation::VaultAgentGithub,
            SESSION,
            true,
            1,
            false,
        ),
        "the prompt's subject was {:?}",
        prompt.subject
    );
    daemon.the_owner_declines(&prompt).await;
}

#[tokio::test]
async fn the_github_token_is_returned_once_the_vault_is_unlocked() {
    // Given a session started on an open vault, which has since idled out, and its agent waiting
    // on its GitHub token
    let daemon = a_daemon_whose_vault_is_open();
    let credential = daemon.the_sessions_github_credential();
    daemon.the_vault_idles_out();
    let mut feed = daemon.the_owners_feed().await;
    let call = tokio::spawn(async move { credential.github_token().await });
    let prompt = the_next_prompt(&mut feed).await;

    // When the owner types the vault's passphrase
    let answered = daemon.the_owner_answers(&prompt, THE_PASSPHRASE).await;

    // Then the agent gets the project account's token, and the vault is open again
    assert_eq!(
        (
            answered,
            what_the_agent_got(call).await,
            daemon.vaults.state(OWNER)
        ),
        (
            (true, String::new()),
            Ok(THE_TOKEN.to_string()),
            VaultState::Open
        )
    );
}

#[tokio::test]
async fn a_session_started_on_a_locked_vault_recovers_after_the_unlock() {
    // Given a session whose start met the vault locked, so it started with no account identity
    let daemon = a_daemon_whose_vault_is_open();
    daemon.the_vault_idles_out();
    let credential = daemon.the_sessions_github_credential();
    let mut feed = daemon.the_owners_feed().await;

    // When its agent asks for its GitHub token, and the owner unlocks the vault
    let call = tokio::spawn(async move { credential.github_token().await });
    let prompt = the_next_prompt(&mut feed).await;
    daemon.the_owner_answers(&prompt, THE_PASSPHRASE).await;

    // Then the session resolves its account now, and the agent gets its token
    assert_eq!(what_the_agent_got(call).await, Ok(THE_TOKEN.to_string()));
}

#[tokio::test]
async fn cancel_decline_or_expiry_fails_the_call_naming_the_vault_and_the_daemon() {
    // Given a session whose vault idled out
    let daemon = a_daemon_whose_vault_is_open();
    let credential = daemon.the_sessions_github_credential();
    daemon.the_vault_idles_out();
    let mut feed = daemon.the_owners_feed().await;

    // When the agent's call is given up (its process went away) …
    let abandoned = {
        let credential = Arc::clone(&credential);
        tokio::spawn(async move { credential.github_token().await })
    };
    the_next_prompt(&mut feed).await;
    abandoned.abort();
    let _ = abandoned.await;
    let after_the_cancel = tokio::time::timeout(AN_UPDATE, async {
        while daemon.waiting_on_the_owner() > 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .is_ok();
    // … and a second call is turned down by the owner
    let declined = tokio::spawn(async move { credential.github_token().await });
    let prompt = the_next_prompt(&mut feed).await;
    daemon.the_owner_declines(&prompt).await;
    let refusal = what_the_agent_got(declined)
        .await
        .expect_err("a declined prompt fails the call");

    // Then the cancelled call withdrew its prompt, and the declined one failed at once, naming the
    // vault and the daemon — never a secret
    assert!(after_the_cancel, "the given-up call's prompt is withdrawn");
    assert!(
        refusal.contains(OWNER)
            && refusal.contains(DAEMON_LABEL)
            && refusal.contains("declined")
            && !refusal.contains(THE_PASSPHRASE),
        "the refusal was {refusal:?}"
    );
    assert_eq!(
        (daemon.waiting_on_the_owner(), daemon.vaults.state(OWNER)),
        (0, VaultState::Locked)
    );
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_prompt_fails_the_call_when_its_mid_session_wait_ends() {
    // Given a session whose vault idled out
    let daemon = a_daemon_whose_vault_is_open();
    let credential = daemon.the_sessions_github_credential();
    daemon.the_vault_idles_out();

    // When its agent asks for its GitHub token and nobody answers
    let asked_at = tokio::time::Instant::now();
    let asked_at_for_real = std::time::Instant::now();
    let refusal = credential
        .github_token()
        .await
        .expect_err("an unanswered prompt fails the call");

    // Then the call waited the mid-session wait (600 s), no longer, and names the vault and daemon.
    // The prompt expires on the wall clock, which runs on while the test's clock is paused: real
    // time spent raising the prompt comes off the wait, to the millisecond the expiry is kept in.
    let waited = asked_at.elapsed();
    let spent_for_real = asked_at_for_real.elapsed() + Duration::from_millis(1);
    let the_wait = Duration::from_secs(600);
    assert!(
        waited <= the_wait && waited + spent_for_real >= the_wait,
        "waited {waited:?}, with {spent_for_real:?} of real time spent"
    );
    assert!(
        refusal.contains(OWNER) && refusal.contains(DAEMON_LABEL),
        "the refusal was {refusal:?}"
    );
    assert_eq!(daemon.waiting_on_the_owner(), 0);
}

/// Another running session of the same owner.
const ANOTHER_SESSION: &str = "fix-logout";

#[tokio::test]
async fn concurrent_calls_on_a_locked_vault_share_one_prompt_and_one_wrong_answer_counts_once() {
    // Given two sessions of one owner whose vault has idled out, and every prompt the owner is shown
    let daemon = a_daemon_whose_vault_is_open();
    let first = daemon.the_sessions_github_credential();
    let second = daemon.the_github_credential_of(ANOTHER_SESSION);
    daemon.the_vault_idles_out();
    let mut feed = daemon.the_owners_feed().await;

    // When the first session's agent fires two GitHub-token calls at once, the other session one more
    let calls = [Arc::clone(&first), first, second]
        .map(|credential| tokio::spawn(async move { credential.github_token().await }));
    // … the owner mistypes the passphrase once, and then types it right
    let asked = the_next_prompt(&mut feed).await;
    daemon.the_owner_answers(&asked, "a wrong passphrase").await;
    let asked_again = the_next_prompt(&mut feed).await;
    let throttled_after_one_mistake = daemon.throttle.allow(OWNER).is_err();
    daemon.the_owner_answers(&asked_again, THE_PASSPHRASE).await;
    let mut tokens = Vec::new();
    for call in calls {
        tokens.push(what_the_agent_got(call).await);
    }

    // Then all three waited on one prompt at a time (the retry replaced it), the one mistake counted
    // once against the backoff, and every call got the token from the single right answer
    assert_eq!(
        (
            daemon.waiting_on_the_owner(),
            throttled_after_one_mistake,
            tokens,
        ),
        (0, false, vec![Ok(THE_TOKEN.to_string()); 3],)
    );
    // … and only those two prompts were ever issued: the feed holds no other, every call having ended
    let mut issued = vec![asked.prompt_id, asked_again.prompt_id];
    while let Some(Some(Ok(update))) = feed.next().now_or_never() {
        if let Some(Update::Issued(prompt)) = update.update {
            issued.push(prompt.prompt_id);
        }
    }
    assert_eq!(issued.len(), 2, "prompts issued: {issued:?}");
}
