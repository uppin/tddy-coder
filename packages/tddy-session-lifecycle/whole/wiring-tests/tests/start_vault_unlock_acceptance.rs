//! Acceptance (`#vault-prompt` 3/5): a session start on a daemon whose credential vault is locked
//! asks the session's owner for the vault passphrase and waits, as it does for a locked SSH key.
//!
//! The daemon is real where the vault and the prompt are: a [`SessionVaults`] over a temporary
//! `auth_storage` holding the owner's vault (created under [`THE_PASSPHRASE`], then locked by a
//! restart), the daemon's one [`UnlockThrottle`], the in-memory prompt registry with the real
//! askpass endpoint raising the prompt, and the operator prompt store (`OperatorPromptService`,
//! `#vault-prompt` 2/5) the owner reads the prompt from and answers it through — from this
//! machine, in plaintext. The start is the gate a start runs ([`settle_the_start_vault`]) under the
//! real [`StartDeadline`]. Tests that wait on a prompt nobody answers pause the clock; tests whose
//! owner reads the feed and answers run on real time, which a paused clock would skip past the
//! prompt's expiry while the owner reads.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use log::{Level, LevelFilter, Log, Metadata, Record};
use pretty_assertions::assert_eq;
use tddy_accounts::DaemonVaultGate;
use tddy_agent_launch::start_deadline::StartDeadline;
use tddy_agent_launch::start_vault_unlock::settle_the_start_vault;
use tddy_credentials::{
    AccountId, CredentialRecord, CredentialStore, ProviderId, SecretString, SessionVaults,
    UnlockThrottle, VaultState, FIRST_VERSION,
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
use tddy_rpc::{Code, Request, RequestMetadata, Status};
use tddy_service_interface::proto::host::{HostPromptKind, HostPromptOperation};
use tddy_service_interface::proto::operator_prompts::operator_prompt_update::Update;
use tddy_service_interface::proto::operator_prompts::{
    AnswerOperatorPromptRequest, DeclineOperatorPromptRequest, OperatorPrompt,
    OperatorPromptService, OperatorPromptUpdate, StreamOperatorPromptsRequest,
};
use tddy_service_interface::proto::session::start_phase::{Boundary, Step};
use tddy_service_interface::proto::session::start_session_event::Event;
use tddy_service_interface::proto::session::{StartSessionEvent, StartSessionRequest};
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tempfile::TempDir;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

/// The daemon's default session start deadline.
const DEADLINE: Duration = Duration::from_secs(600);
/// What the operator calls this daemon.
const DAEMON_LABEL: &str = "workstation";
/// The vault's owner: the GitHub user the session is started for.
const OWNER: &str = TEST_USER;
const OWNER_TOKEN: &str = "owner-session-token";
const THE_PASSPHRASE: &str = "correct horse battery staple";
const A_WRONG_PASSPHRASE: &str = "incorrect horse battery staple";
/// The orchestrating session an agent tool's start acts for.
const ORCHESTRATOR: &str = "home-1";
/// How long a test waits for the feed to show something before calling it missing.
const AN_UPDATE: Duration = Duration::from_secs(5);

// -- the daemon ----------------------------------------------------------------------------------

struct ADaemon {
    vaults: Arc<SessionVaults>,
    gate: DaemonVaultGate,
    prompts: Arc<InMemoryHostPromptRegistry>,
    endpoint: AskpassEndpoint,
    service: HostServiceImpl,
    storage: TempDir,
    _keys: TempDir,
    _host: TempDir,
}

fn a_github_record(token: &str) -> CredentialRecord {
    CredentialRecord {
        provider: ProviderId::new("github"),
        account: AccountId::new(OWNER),
        label: "Work".to_string(),
        secret: SecretString::new(token),
        metadata: Default::default(),
        updated_at: 1,
        version: FIRST_VERSION,
    }
}

/// A daemon whose owner created their vault under [`THE_PASSPHRASE`] at a sign-in, then restarted:
/// the vault is locked.
fn a_daemon_whose_vault_is_locked() -> ADaemon {
    let daemon = a_daemon_with_no_vault();
    let before_restart = SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        daemon.storage.path(),
    );
    before_restart
        .retain(OWNER, a_github_record("gho_from_the_sign_in"))
        .unwrap();
    before_restart
        .create(OWNER, &SecretString::new(THE_PASSPHRASE))
        .unwrap();
    assert_eq!(daemon.vaults.state(OWNER), VaultState::Locked);
    daemon
}

/// A daemon whose owner never created a vault here.
fn a_daemon_with_no_vault() -> ADaemon {
    let storage = TempDir::new().unwrap();
    let keys = TempDir::new().unwrap();
    let host = TempDir::new().unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let endpoint = AskpassEndpoint::new(
        prompts.clone(),
        Arc::new(FileHostKeypair::with_fs(
            keys.path(),
            tddy_fs_testing::disk_fs(),
        )),
    );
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
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        storage.path(),
    ));
    ADaemon {
        gate: DaemonVaultGate::new(
            vaults.clone(),
            Arc::new(UnlockThrottle::default()),
            DAEMON_LABEL,
        ),
        vaults,
        prompts,
        endpoint,
        service,
        storage,
        _keys: keys,
        _host: host,
    }
}

fn from_this_machine() -> RequestMetadata {
    RequestMetadata::over_http_from("127.0.0.1:51234".parse::<SocketAddr>().unwrap(), false)
}

/// A start at the New-session form.
fn a_form_start() -> StartSessionRequest {
    StartSessionRequest::default()
}

/// A start an agent tool made for the orchestrating session [`ORCHESTRATOR`].
fn an_agent_tools_start() -> StartSessionRequest {
    StartSessionRequest {
        orchestrator_session_id: ORCHESTRATOR.to_string(),
        ..Default::default()
    }
}

impl ADaemon {
    /// The start `req` settles its owner's vault, asking through this daemon's askpass endpoint.
    async fn start(
        &self,
        req: StartSessionRequest,
        progress: &AttachmentProgressSink,
        cancel: &CancellationToken,
        expires_at: Instant,
    ) -> Result<(), Status> {
        settle_the_start_vault(
            &self.gate,
            &req,
            Some(OWNER),
            Some(&self.endpoint),
            progress,
            cancel,
            expires_at,
        )
        .await
    }

    /// The owner's prompt feed on this daemon, read from this machine.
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

    /// The owner types `passphrase` into `prompt` on this machine.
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

    /// The owner turns `prompt` down.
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

    /// The prompts still waiting on the owner.
    fn waiting_on_the_owner(&self) -> usize {
        self.prompts.pending(OWNER, now_unix_ms()).len()
    }

    /// How many unlock slots the owner's vault file holds.
    fn unlock_slots_on_disk(&self) -> usize {
        CredentialStore::open_with_passphrase_on(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            &CredentialStore::path_in(self.storage.path(), OWNER),
            &SecretString::new(THE_PASSPHRASE),
            OWNER,
        )
        .unwrap()
        .unlock_slot_ids()
        .unwrap()
        .len()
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
    .expect("the start raised a vault prompt")
}

// -- the start's progress -------------------------------------------------------------------------

fn a_start_progress() -> (
    AttachmentProgressSink,
    UnboundedReceiver<Result<StartSessionEvent, Status>>,
) {
    let (tx, rx) = unbounded_channel();
    (AttachmentProgressSink::streaming(tx), rx)
}

/// The `(step, boundary, detail)` of every phase reported.
fn the_phases_reported(
    rx: &mut UnboundedReceiver<Result<StartSessionEvent, Status>>,
) -> Vec<(i32, i32, String)> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|item| match item.ok()?.event? {
            Event::Phase(phase) => Some((phase.step, phase.boundary, phase.detail)),
            _ => None,
        })
        .collect()
}

fn the_waiting_detail() -> String {
    format!("waiting for the passphrase of {OWNER}'s credential vault on {DAEMON_LABEL}")
}

async fn nothing_to_undo(_: ()) -> Result<(), Status> {
    Ok(())
}

// -- tests ----------------------------------------------------------------------------------------

#[tokio::test]
async fn a_start_on_a_locked_vault_raises_one_vault_prompt_and_reports_vault_unlock() {
    // Given a daemon whose owner's vault is locked, and the owner watching their prompts
    let daemon = a_daemon_whose_vault_is_locked();
    let mut feed = daemon.the_owners_feed().await;
    let (progress, mut reported) = a_start_progress();
    let cancel = CancellationToken::new();

    // When a start at the New-session form settles the vault (and is cancelled once the owner
    // has seen the prompt)
    let (started, prompt) = tokio::join!(
        daemon.start(
            a_form_start(),
            &progress,
            &cancel,
            Instant::now() + DEADLINE
        ),
        async {
            let prompt = the_next_prompt(&mut feed).await;
            let waiting = daemon.waiting_on_the_owner();
            cancel.cancel();
            (prompt, waiting)
        },
    );
    let (prompt, waiting) = prompt;

    // Then one vault prompt reached the owner, naming the vault and the daemon, about a start, and
    // the start reported that it waited on it
    assert_eq!(
        (
            HostPromptKind::try_from(prompt.kind),
            HostPromptOperation::try_from(prompt.operation),
            prompt.subject.contains(OWNER),
            prompt.subject.contains(DAEMON_LABEL),
            waiting,
            the_phases_reported(&mut reported).first().cloned(),
        ),
        (
            Ok(HostPromptKind::VaultPassphrase),
            Ok(HostPromptOperation::VaultSessionStart),
            true,
            true,
            1,
            Some((
                Step::VaultUnlock as i32,
                Boundary::Begin as i32,
                the_waiting_detail()
            )),
        ),
        "{}",
        prompt.subject
    );
    assert!(started.is_err(), "the cancelled start did not proceed");
}

#[tokio::test]
async fn the_start_proceeds_once_the_vault_prompt_is_answered_through_the_store() {
    // Given a daemon whose owner's vault is locked
    let daemon = a_daemon_whose_vault_is_locked();
    let slots_before = daemon.unlock_slots_on_disk();
    let mut feed = daemon.the_owners_feed().await;
    let (progress, mut reported) = a_start_progress();
    let cancel = CancellationToken::new();

    // When a start asks, and the owner types the passphrase on this machine
    let (started, answered) = tokio::join!(
        daemon.start(
            a_form_start(),
            &progress,
            &cancel,
            Instant::now() + DEADLINE
        ),
        async {
            let prompt = the_next_prompt(&mut feed).await;
            daemon.the_owner_answers(&prompt, THE_PASSPHRASE).await
        },
    );

    // Then the start went on with the vault open, minted no unlock slot, and its wait ended
    assert_eq!(
        (
            started.map_err(|status| status.message().to_string()),
            answered,
            daemon.vaults.state(OWNER),
            daemon.unlock_slots_on_disk(),
            the_phases_reported(&mut reported),
        ),
        (
            Ok(()),
            (true, String::new()),
            VaultState::Open,
            slots_before,
            vec![
                (
                    Step::VaultUnlock as i32,
                    Boundary::Begin as i32,
                    the_waiting_detail()
                ),
                (
                    Step::VaultUnlock as i32,
                    Boundary::End as i32,
                    String::new()
                ),
            ],
        )
    );
}

#[tokio::test]
async fn a_wrong_passphrase_is_asked_again_and_the_third_fails_naming_the_vault_and_daemon() {
    // Given a daemon whose owner's vault is locked
    let daemon = a_daemon_whose_vault_is_locked();
    let mut feed = daemon.the_owners_feed().await;
    let (progress, _reported) = a_start_progress();
    let cancel = CancellationToken::new();

    // When the owner answers every prompt the start raises with a wrong passphrase
    let (started, subjects) = tokio::join!(
        daemon.start(
            a_form_start(),
            &progress,
            &cancel,
            Instant::now() + DEADLINE
        ),
        async {
            let mut subjects = Vec::new();
            for _ in 0..3 {
                let prompt = the_next_prompt(&mut feed).await;
                subjects.push(prompt.subject.clone());
                daemon.the_owner_answers(&prompt, A_WRONG_PASSPHRASE).await;
            }
            subjects
        },
    );
    let refused = started.expect_err("three wrong passphrases open nothing");

    // Then it asked three times — saying from the second on that the last answer did not open
    // it — and failed naming the vault and the daemon, leaving the vault locked
    assert_eq!(
        (
            subjects
                .iter()
                .map(|subject| subject.contains("did not open"))
                .collect::<Vec<_>>(),
            refused.code(),
            refused.message().contains(OWNER),
            refused.message().contains(DAEMON_LABEL),
            daemon.vaults.state(OWNER),
            daemon.waiting_on_the_owner(),
        ),
        (
            vec![false, true, true],
            Code::FailedPrecondition,
            true,
            true,
            VaultState::Locked,
            0,
        ),
        "{}",
        refused.message()
    );
}

#[tokio::test(start_paused = true)]
async fn cancelling_the_start_or_declining_ends_the_wait_at_once_and_withdraws_the_prompt() {
    // Given a start waiting on a vault prompt nobody answers
    let daemon = a_daemon_whose_vault_is_locked();
    let (progress, _reported) = a_start_progress();
    let cancel = CancellationToken::new();
    let began = Instant::now();

    // When the start is cancelled five seconds in
    let canceller = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        canceller.cancel();
    });
    let refused = daemon
        .start(a_form_start(), &progress, &cancel, began + DEADLINE)
        .await
        .expect_err("a cancelled start does not get its vault");

    // Then it stopped waiting at the cancel, saying so, and the prompt is gone
    assert_eq!(
        (
            refused.message().contains("cancelled"),
            began.elapsed(),
            daemon.waiting_on_the_owner(),
        ),
        (true, Duration::from_secs(5), 0),
        "{}",
        refused.message()
    );

    // And when another start's prompt is declined by its owner instead
    tokio::time::resume();
    let mut feed = daemon.the_owners_feed().await;
    let declined_at = std::time::Instant::now();
    let not_cancelled = CancellationToken::new();
    let (started, ()) = tokio::join!(
        daemon.start(
            a_form_start(),
            &progress,
            &not_cancelled,
            Instant::now() + DEADLINE
        ),
        async {
            let prompt = the_next_prompt(&mut feed).await;
            daemon.the_owner_declines(&prompt).await;
        },
    );
    let refused = started.expect_err("a declined prompt opens nothing");

    // Then that start failed at once, saying the owner declined, and nothing waits on them
    assert_eq!(
        (
            refused.message().contains("declined"),
            declined_at.elapsed() < AN_UPDATE,
            daemon.waiting_on_the_owner(),
        ),
        (true, true, 0),
        "{}",
        refused.message()
    );
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_vault_prompt_fails_the_start_before_its_deadline() {
    // Given a start under the default deadline whose owner never answers
    let daemon = a_daemon_whose_vault_is_locked();
    let (progress, _reported) = a_start_progress();
    let cancel = CancellationToken::new();
    let began = Instant::now();
    let expires_at = began + DEADLINE;

    // When the start runs
    let refused = StartDeadline::new(DEADLINE)
        .run(
            &progress,
            &cancel,
            |sink| {
                let (daemon, cancel) = (&daemon, &cancel);
                async move {
                    daemon
                        .start(a_form_start(), &sink, cancel, expires_at)
                        .await
                }
            },
            nothing_to_undo,
        )
        .await
        .expect_err("nobody unlocked the vault");

    // Then the start failed on the vault — naming it and the daemon — before its deadline. The
    // prompt's wall-clock expiry is not asserted: this clock is paused, so the registry still
    // holds it, as the key's deadline test likewise asserts no registry state.
    assert_eq!(
        (
            refused.code(),
            refused.message().contains(OWNER),
            refused.message().contains(DAEMON_LABEL),
            began.elapsed() < DEADLINE,
        ),
        (Code::FailedPrecondition, true, true, true),
        "{}",
        refused.message()
    );
}

#[tokio::test(start_paused = true)]
async fn an_uninitialized_vault_fails_the_start_without_a_prompt() {
    // Given a daemon where the owner never created a vault
    let daemon = a_daemon_with_no_vault();
    let mut issued = daemon.prompts.subscribe();
    let (progress, mut reported) = a_start_progress();

    // When a start settles it
    let refused = daemon
        .start(
            a_form_start(),
            &progress,
            &CancellationToken::new(),
            Instant::now() + DEADLINE,
        )
        .await
        .expect_err("there is no vault to open");

    // Then it failed at once, telling the owner to sign in to create one, and asked nobody
    assert_eq!(
        (
            refused.code(),
            refused.message().contains("sign in"),
            issued.try_recv().is_err(),
            the_phases_reported(&mut reported),
        ),
        (Code::FailedPrecondition, true, true, vec![]),
        "{}",
        refused.message()
    );
}

#[tokio::test]
async fn an_agent_tool_start_asks_in_the_orchestrators_inbox() {
    // Given a daemon whose owner's vault is locked
    let daemon = a_daemon_whose_vault_is_locked();
    let mut feed = daemon.the_owners_feed().await;
    let (progress, _reported) = a_start_progress();
    let cancel = CancellationToken::new();
    let asked_at = now_unix_ms();

    // When an agent tool's start, made for the orchestrating session, settles the vault
    let (_, prompt) = tokio::join!(
        daemon.start(
            an_agent_tools_start(),
            &progress,
            &cancel,
            Instant::now() + DEADLINE
        ),
        async {
            let prompt = the_next_prompt(&mut feed).await;
            cancel.cancel();
            prompt
        },
    );

    // Then the prompt belongs to the orchestrating session's inbox and waits as a mid-session one
    // does (bounded by what is left of the start), not the two minutes of a form
    let lives_for = Duration::from_millis((prompt.expires_at_unix_ms - asked_at) as u64);
    assert_eq!(
        (
            prompt.session_id.as_str(),
            lives_for > Duration::from_secs(120),
        ),
        (ORCHESTRATOR, true),
        "the prompt lives for {lives_for:?}"
    );
}

#[tokio::test]
async fn no_passphrase_reaches_a_log_an_error_or_a_response() {
    // Given a daemon whose owner's vault is locked, with every log line recorded
    let recording = LogRecording::started();
    let daemon = a_daemon_whose_vault_is_locked();
    let mut feed = daemon.the_owners_feed().await;
    let (progress, mut reported) = a_start_progress();
    let cancel = CancellationToken::new();

    // When one start is answered wrongly three times, and a second with the right passphrase
    let (failed, wrong_responses) = tokio::join!(
        daemon.start(
            a_form_start(),
            &progress,
            &cancel,
            Instant::now() + DEADLINE
        ),
        async {
            let mut responses = Vec::new();
            for _ in 0..3 {
                let prompt = the_next_prompt(&mut feed).await;
                responses.push(daemon.the_owner_answers(&prompt, A_WRONG_PASSPHRASE).await);
            }
            responses
        },
    );
    let (opened, right_response) = tokio::join!(
        daemon.start(
            a_form_start(),
            &progress,
            &cancel,
            Instant::now() + DEADLINE
        ),
        async {
            let prompt = the_next_prompt(&mut feed).await;
            daemon.the_owner_answers(&prompt, THE_PASSPHRASE).await
        },
    );

    // Then neither passphrase is in the start's error, an answer's response, the start's progress
    // or any log line
    let error = failed
        .expect_err("three wrong passphrases")
        .message()
        .to_string();
    let responses = format!("{wrong_responses:?} {right_response:?}");
    let progress = format!("{:?}", the_phases_reported(&mut reported));
    for passphrase in [A_WRONG_PASSPHRASE, THE_PASSPHRASE] {
        assert!(!error.contains(passphrase), "the error: {error}");
        assert!(
            !responses.contains(passphrase),
            "the responses: {responses}"
        );
        assert!(!progress.contains(passphrase), "the progress: {progress}");
        recording.assert_nothing_recorded_contains(passphrase);
    }
    assert!(opened.is_ok(), "the right passphrase opened the vault");
}

// -- a log recorder: nothing in this binary installs one, and the passphrase must reach none -----

static RECORDED: Mutex<Option<Arc<Mutex<Vec<String>>>>> = Mutex::new(None);
static INSTALL: Once = Once::new();
const MARKER: &str = "vault-start-recording-live";

struct Recorder;

impl Log for Recorder {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &Record<'_>) {
        if let Some(buffer) = RECORDED.lock().expect("slot").as_ref() {
            buffer.lock().expect("buffer").push(format!(
                "{} {} {}",
                record.level(),
                record.target(),
                record.args()
            ));
        }
    }
    fn flush(&self) {}
}

struct LogRecording {
    lines: Arc<Mutex<Vec<String>>>,
}

impl LogRecording {
    fn started() -> Self {
        let lines = Arc::new(Mutex::new(Vec::new()));
        *RECORDED.lock().expect("slot") = Some(Arc::clone(&lines));
        INSTALL.call_once(|| {
            let _ = log::set_boxed_logger(Box::new(Recorder))
                .map(|()| log::set_max_level(LevelFilter::Trace));
        });
        log::log!(Level::Info, "{MARKER}");
        Self { lines }
    }

    /// Asserts `secret` reached no line — and that lines were recorded at all, so a recorder that
    /// failed to install cannot make this pass by capturing nothing.
    fn assert_nothing_recorded_contains(&self, secret: &str) {
        let lines = self.lines.lock().expect("buffer").clone();
        assert!(
            lines.iter().any(|l| l.contains(MARKER)),
            "nothing was recorded at all"
        );
        let leaked: Vec<_> = lines.iter().filter(|l| l.contains(secret)).collect();
        assert!(
            leaked.is_empty(),
            "the passphrase reached the logs: {leaked:?}"
        );
    }
}

impl Drop for LogRecording {
    fn drop(&mut self) {
        *RECORDED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
