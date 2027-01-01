//! Acceptance (`#vault-prompt` 5/5): resuming a session whose owner's vault is locked asks the owner
//! for its passphrase — waiting as long as a start does, since the operator just pressed Resume —
//! before the resume resolves the session's account.
//!
//! The gate is the one every resume path calls first ([`SessionVaultSettle::before_resume`]); the
//! vault, the throttle, the askpass endpoint and the prompt store are the daemon's real ones.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use pretty_assertions::assert_eq;
use tddy_accounts::DaemonVaultGate;
use tddy_accounts_records::{META_SUBJECT, META_SUBJECT_ID, PROVIDER_GITHUB};
use tddy_agent_launch::session_acting_identity::SessionAccountAccess;
use tddy_agent_launch::session_vault_settle::SessionVaultSettle;
use tddy_credentials::{
    AccountId, CredentialRecord, ProviderId, SecretString, SessionVaults, UnlockThrottle,
    VaultState, FIRST_VERSION,
};
use tddy_daemon_kernel::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_host_service::askpass::AskpassEndpoint;
use tddy_host_service::host_keypair::FileHostKeypair;
use tddy_host_service::host_prompts::InMemoryHostPromptRegistry;
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::service::HostServiceImpl;
use tddy_host_service::test_util::{test_config, TEST_USER};
use tddy_projects::project_storage::AccountAssignment;
use tddy_rpc::{Request, RequestMetadata, Status};
use tddy_service_interface::proto::host::{HostPromptKind, HostPromptOperation};
use tddy_service_interface::proto::operator_prompts::operator_prompt_update::Update;
use tddy_service_interface::proto::operator_prompts::{
    AnswerOperatorPromptRequest, OperatorPrompt, OperatorPromptService, OperatorPromptUpdate,
    StreamOperatorPromptsRequest,
};
use tempfile::TempDir;

const DAEMON_LABEL: &str = "workstation";
const OWNER: &str = TEST_USER;
const OWNER_TOKEN: &str = "owner-session-token";
const THE_PASSPHRASE: &str = "correct horse battery staple";
/// The stopped session the operator resumes.
const SESSION: &str = "fix-login";
const THE_ACCOUNT: &str = "acct-ada";
const THE_TOKEN: &str = "gho_the_projects_account";
/// How long a prompt raised for a resume stays answerable: the at-start wait.
const AT_START_WAIT: Duration = Duration::from_secs(120);
const AN_UPDATE: Duration = Duration::from_secs(5);

struct ADaemon {
    vaults: Arc<SessionVaults>,
    settle: SessionVaultSettle,
    service: HostServiceImpl,
    _storage: TempDir,
    _keys: TempDir,
    _host: TempDir,
}

/// A daemon whose owner created their vault, holding the project's account, then restarted: the
/// vault is locked.
fn a_daemon_whose_vault_is_locked() -> ADaemon {
    let storage = TempDir::new().unwrap();
    let keys = TempDir::new().unwrap();
    let host = TempDir::new().unwrap();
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
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        storage.path(),
    ));
    assert_eq!(vaults.state(OWNER), VaultState::Locked);
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let endpoint = AskpassEndpoint::new(
        prompts.clone(),
        Arc::new(FileHostKeypair::with_fs(
            keys.path(),
            tddy_fs_testing::disk_fs(),
        )),
    );
    let gate = DaemonVaultGate::new(
        vaults.clone(),
        Arc::new(UnlockThrottle::default()),
        DAEMON_LABEL,
    );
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
    .with_host_prompts(prompts);
    ADaemon {
        vaults,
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

    async fn the_owner_answers(&self, prompt: &OperatorPrompt) -> bool {
        self.service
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
            .into_inner()
            .accepted
    }

    /// The session's account, resolved over the owner's vault as it stands now.
    fn the_sessions_account_token(&self) -> Result<String, String> {
        SessionAccountAccess::for_subject(
            &tddy_fs_testing::disk_fs(),
            Some(self.vaults.clone()),
            OWNER,
        )
        .acting_token(&[AccountAssignment {
            provider: PROVIDER_GITHUB.to_string(),
            account_id: THE_ACCOUNT.to_string(),
        }])
        .map(|acting| acting.token)
        .map_err(|refusal| refusal.to_string())
    }
}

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
    .expect("the resume raised a vault prompt")
}

#[tokio::test]
async fn a_resume_on_a_locked_vault_asks_before_resolving_its_account() {
    // Given a stopped session whose owner's vault is locked: its account cannot be resolved
    let daemon = a_daemon_whose_vault_is_locked();
    let before = daemon.the_sessions_account_token();
    let mut feed = daemon.the_owners_feed().await;

    // When the operator resumes it
    let settle = daemon.settle.clone();
    let resume = tokio::spawn(async move { settle.before_resume(OWNER, SESSION).await });
    let asked_at_ms = now_unix_ms();
    let prompt = the_next_prompt(&mut feed).await;
    let waiting_before_the_answer = !resume.is_finished();
    let answered = daemon.the_owner_answers(&prompt).await;
    let resumed = tokio::time::timeout(AN_UPDATE, resume)
        .await
        .expect("the resume goes on once the vault opens")
        .expect("the gate does not panic");

    // Then the resume asked the owner in that session's inbox, about the resume, for as long as a
    // start waits; once the vault opened it went on, and the session's account resolves now
    let lasts_ms = prompt.expires_at_unix_ms - asked_at_ms;
    assert_eq!(
        (
            HostPromptKind::try_from(prompt.kind).unwrap(),
            HostPromptOperation::try_from(prompt.operation).unwrap(),
            prompt.session_id.as_str(),
            waiting_before_the_answer,
            answered,
            resumed.map_err(|status| status.message().to_string()),
            daemon.the_sessions_account_token(),
        ),
        (
            HostPromptKind::VaultPassphrase,
            HostPromptOperation::VaultResume,
            SESSION,
            true,
            true,
            Ok(()),
            Ok(THE_TOKEN.to_string()),
        )
    );
    assert!(
        before.is_err(),
        "the account did not resolve on a locked vault: {before:?}"
    );
    assert!(
        lasts_ms <= AT_START_WAIT.as_millis() as i64 + 1_000,
        "a resume's prompt lasts the at-start wait, not the mid-session one: {lasts_ms} ms"
    );
}
