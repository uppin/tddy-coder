//! Integration tests for the daemon's askpass endpoint: what happens between "the key loader needs
//! a passphrase" and "the operator's answer is decrypted".
//!
//! Everything ssh-specific is covered where ssh really runs, in
//! `tddy-agent-launch/whole/wiring-tests/tests/clone_askpass_acceptance.rs`. What is pinned here needs no ssh: whose
//! prompt it is, how long it waits, what it refuses, and — above all — that the decrypted answer
//! reaches nothing but the key loader.
//!
//! Feature: docs/dev/ft/daemon/clone-ssh-passphrase.md

use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use log::{Level, LevelFilter, Log, Metadata, Record};
use tddy_host_service::askpass::{AskpassEndpoint, AskpassOutcome};
use tddy_host_service::host_keypair::{FileHostKeypair, HostKeypair};
use tddy_host_service::host_prompts::{
    AnswerRejection, HostPromptRegistry, InMemoryHostPromptRegistry, PromptKind,
};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::test_util::encrypt_for_host;
use tddy_testing_commons::wait::eventually_awaiting;

const OPERATOR: &str = "ada";
const SECRET: &str = "correct horse battery staple";
/// The subject a key is asked about under: the key, on the machine it lives on.
const KEY_SUBJECT: &str = "/home/coder/.ssh/id_ed25519 on ssh target ada/devbox";

struct Host {
    prompts: Arc<InMemoryHostPromptRegistry>,
    keypair: Arc<FileHostKeypair>,
    endpoint: Arc<AskpassEndpoint>,
    _keys: tempfile::TempDir,
}

async fn a_host() -> Host {
    a_host_whose_prompts_wait(None).await
}

async fn a_host_whose_prompts_wait(window: Option<Duration>) -> Host {
    let keys = tempfile::tempdir().expect("a directory for the host keypair");
    let keypair = Arc::new(FileHostKeypair::with_fs(
        keys.path(),
        tddy_fs_testing::disk_fs(),
    ));
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let mut endpoint = AskpassEndpoint::new(prompts.clone(), keypair.clone());
    if let Some(window) = window {
        endpoint = endpoint.answer_window(window);
    }
    Host {
        prompts,
        keypair,
        endpoint: Arc::new(endpoint),
        _keys: keys,
    }
}

impl Host {
    /// The daemon asks `operator` for the passphrase, on a task, the way the key loader would.
    fn the_daemon_asks(
        &self,
        operator: &'static str,
        subject: &'static str,
    ) -> tokio::task::JoinHandle<AskpassOutcome> {
        let endpoint = Arc::clone(&self.endpoint);
        tokio::spawn(async move { endpoint.ask_operator(operator, subject).await })
    }

    /// The prompt `user` is being shown, once there is one.
    async fn the_prompt_shown_to(
        &self,
        user: &str,
    ) -> tddy_host_service::host_prompts::PendingPrompt {
        eventually_awaiting("a prompt for the operator", Duration::from_secs(5), || {
            std::future::ready(
                self.prompts
                    .pending(user, now_unix_ms())
                    .into_iter()
                    .next()
                    .ok_or_else(|| "no prompt yet".to_string()),
            )
        })
        .await
    }

    /// `user` types `answer`, encrypted the way the browser encrypts it.
    fn answers(&self, prompt_id: &str, user: &str, answer: &str) -> Result<(), AnswerRejection> {
        let spki = self.keypair.published().expect("a published key").spki_der;
        self.prompts.answer(
            prompt_id,
            user,
            encrypt_for_host(&spki, answer.as_bytes()),
            now_unix_ms(),
        )
    }
}

// -- whose prompt it is ------------------------------------------------------------------------

#[tokio::test]
async fn asking_an_operator_raises_their_passphrase_prompt_and_returns_the_decrypted_answer() {
    // Given the daemon loading a key on ada's behalf
    let host = a_host().await;
    let asking = host.the_daemon_asks(OPERATOR, KEY_SUBJECT);

    // When ada is shown the prompt and answers it
    let prompt = host.the_prompt_shown_to(OPERATOR).await;
    host.answers(&prompt.prompt_id, OPERATOR, SECRET)
        .expect("her own prompt takes her answer");

    // Then it was a passphrase prompt naming the key on its machine, and her answer comes back
    // decrypted
    assert_eq!(
        (prompt.kind, prompt.subject.as_str()),
        (PromptKind::SshKeyPassphrase, KEY_SUBJECT)
    );
    match asking.await.expect("the request finished") {
        AskpassOutcome::Answer(answer) => assert_eq!(answer, SECRET.as_bytes()),
        other => panic!("the loader should have been handed the passphrase, got {other:?}"),
    }
}

// -- time and expiry ---------------------------------------------------------------------------

#[tokio::test]
async fn an_operators_prompt_nobody_answers_expires() {
    // Given a host whose asks wait 300 ms, and an operator who never answers
    let host = a_host_whose_prompts_wait(Some(Duration::from_millis(300))).await;

    // When the daemon asks ada directly
    let started = std::time::Instant::now();
    let outcome = host.endpoint.ask_operator(OPERATOR, KEY_SUBJECT).await;

    // Then it is told nobody answered — promptly, not after the prompt's whole lifetime
    assert!(matches!(outcome, AskpassOutcome::Expired), "{outcome:?}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "waited {:?}",
        started.elapsed()
    );
}

// -- the secret --------------------------------------------------------------------------------

#[tokio::test]
async fn the_decrypted_answer_appears_in_no_log_line_or_error() {
    // Given every log line this process emits being recorded
    let recording = LogRecording::started();
    let host = a_host().await;

    // When a passphrase goes through the endpoint end to end
    let asking = host.the_daemon_asks(OPERATOR, KEY_SUBJECT);
    let prompt = host.the_prompt_shown_to(OPERATOR).await;
    host.answers(&prompt.prompt_id, OPERATOR, SECRET)
        .expect("answered");
    let outcome = asking.await.expect("finished");

    // Then it is in the outcome the loader receives, and nowhere that prints
    assert!(matches!(outcome, AskpassOutcome::Answer(_)));
    assert!(
        !format!("{outcome:?}").contains(SECRET),
        "the outcome's Debug output prints the passphrase"
    );
    recording.assert_nothing_recorded_contains(SECRET);
}

// -- the key loader's operator (`#key-unlock` 1/7) ---------------------------------------------

/// The milliseconds the prompt `host` raises for a request waiting `wait` lives, as issued: its
/// expiry, less the moment the request was made (within the time the issue itself took).
async fn the_lifetime_of_a_prompt_waiting(wait: tddy_ssh_key_api::api::PromptWait) -> (i64, i64) {
    let host = a_host().await;
    let endpoint = Arc::clone(&host.endpoint);
    let before = now_unix_ms();
    let asking = tokio::spawn(async move {
        let context = tddy_ssh_key_api::api::PromptContext {
            session_id: Some("s-1".to_string()),
            operation: tddy_ssh_key_api::api::KeyOperation::AgentGit,
        };
        tddy_ssh_key_api::api::OperatorPassphrase::ask(
            endpoint.as_ref(),
            tddy_ssh_key_api::api::PassphraseRequest {
                operator: OPERATOR,
                subject: KEY_SUBJECT,
                wait,
                context: &context,
            },
        )
        .await
    });
    let prompt = host.the_prompt_shown_to(OPERATOR).await;
    let after = now_unix_ms();
    host.answers(&prompt.prompt_id, OPERATOR, SECRET)
        .expect("her own prompt takes her answer");
    let _ = asking.await;
    (
        prompt.expires_at_unix_ms - after,
        prompt.expires_at_unix_ms - before,
    )
}

#[tokio::test]
async fn a_mid_session_prompt_expires_after_ten_minutes_and_a_start_prompt_after_two() {
    // Given the loader asking ada once mid-session and once at a start
    // When each prompt is shown to her
    let mid_session =
        the_lifetime_of_a_prompt_waiting(tddy_ssh_key_api::api::PromptWait::MidSession).await;
    let at_start =
        the_lifetime_of_a_prompt_waiting(tddy_ssh_key_api::api::PromptWait::AtStart).await;

    // Then the mid-session one lives ten minutes and the start one two, from when it was asked
    let lives = |(least, most): (i64, i64), millis: i64| least <= millis && millis <= most;
    assert!(lives(mid_session, 600_000), "mid-session: {mid_session:?}");
    assert!(lives(at_start, 120_000), "at a start: {at_start:?}");
}

/// n125: a session start that is cancelled, or runs out of time, while its passphrase prompt is
/// open drops the loader's ask; the prompt it raised must leave the operator's screen with it
/// rather than stay answerable for nothing until it expires.
#[tokio::test]
async fn a_loader_ask_nobody_waits_on_any_more_withdraws_its_prompt() {
    // Given the loader asking ada mid-session, her prompt on her screen
    let host = a_host().await;
    let endpoint = Arc::clone(&host.endpoint);
    let asking = tokio::spawn(async move {
        let context = tddy_ssh_key_api::api::PromptContext {
            session_id: Some("s-1".to_string()),
            operation: tddy_ssh_key_api::api::KeyOperation::Clone,
        };
        tddy_ssh_key_api::api::OperatorPassphrase::ask(
            endpoint.as_ref(),
            tddy_ssh_key_api::api::PassphraseRequest {
                operator: OPERATOR,
                subject: KEY_SUBJECT,
                wait: tddy_ssh_key_api::api::PromptWait::MidSession,
                context: &context,
            },
        )
        .await
    });
    let prompt = host.the_prompt_shown_to(OPERATOR).await;

    // When the operation waiting on it gives up
    asking.abort();
    let _ = asking.await;

    // Then her prompt is withdrawn: no longer pending, and her answer finds nothing to answer
    assert_eq!(
        (
            host.prompts
                .pending(OPERATOR, now_unix_ms())
                .into_iter()
                .map(|pending| pending.prompt_id)
                .collect::<Vec<_>>(),
            host.answers(&prompt.prompt_id, OPERATOR, SECRET),
        ),
        (Vec::new(), Err(AnswerRejection::UnknownPrompt))
    );
}

// -- a log recorder: nothing in this binary installs one, and the secret must reach none -------

static RECORDED: Mutex<Option<Arc<Mutex<Vec<String>>>>> = Mutex::new(None);
static INSTALL: Once = Once::new();
const MARKER: &str = "askpass-recording-live";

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

// -- answers taken by the operator prompt store (`#vault-prompt` 2/5) -------------------------

#[tokio::test]
async fn a_plaintext_answer_needs_no_decryption_and_a_declined_prompt_refuses() {
    // Given the daemon asking ada twice
    let host = a_host().await;
    let answered = host.the_daemon_asks(OPERATOR, KEY_SUBJECT);
    let first = host.the_prompt_shown_to(OPERATOR).await;

    // When she types the first answer on this machine, which the store hands over in plaintext
    host.prompts
        .answer_plaintext(
            &first.prompt_id,
            OPERATOR,
            tddy_ssh_key_api::api::Passphrase::from_plaintext(SECRET.as_bytes().to_vec()),
            now_unix_ms(),
        )
        .expect("her own prompt takes her answer");
    let answered = answered.await.expect("the request finished");
    // ...and turns the second one down
    let declined = host.the_daemon_asks(OPERATOR, KEY_SUBJECT);
    let second = host.the_prompt_shown_to(OPERATOR).await;
    host.prompts
        .decline(&second.prompt_id, OPERATOR, now_unix_ms())
        .expect("her own prompt takes her decline");
    let declined = declined.await.expect("the request finished");

    // Then the loader gets the passphrase as typed, and the declined ask is refused, not expired
    match (answered, declined) {
        (AskpassOutcome::Answer(answer), AskpassOutcome::Refused(why)) => {
            assert_eq!(answer, SECRET.as_bytes());
            assert_eq!(why, "the operator declined the prompt");
        }
        other => panic!("expected the answer and a refusal, got {other:?}"),
    }
}
