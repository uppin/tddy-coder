//! Acceptance: a session start that needs a target's locked SSH key asks for its passphrase as
//! part of the start (n125) — it says what it waits on, an unanswered prompt fails the start naming
//! the key before the start's deadline, and a cancelled start stops waiting at once.
//!
//! The start is the real [`StartDeadline`] running the real key settle
//! ([`tddy_ssh_key::settle_git_key`]) through the start's asker ([`StartKeyAsker`]). The target is
//! an [`InMemoryShell`] answering the key check's probes as a Coder workspace whose
//! `~/.ssh/id_ed25519` has a passphrase its agent does not hold. The session's owner is a stand-in
//! who never answers: their prompt ends when its own wait does, as the daemon's does. No process
//! runs, so the clock is paused and the deadlines cost no wall time.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-19-target-key-unlock-in-start.md

use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_agent_launch::start_deadline::StartDeadline;
use tddy_agent_launch::start_key_unlock::StartKeyAsker;
use tddy_remote_shell::{ExecOutput, InMemoryShell};
use tddy_rpc::{Code, Status};
use tddy_service::proto::session::start_phase::{Boundary, Step};
use tddy_service::proto::session::start_session_event::Event;
use tddy_service::proto::session::StartSessionEvent;
use tddy_session_files::attachment_progress::AttachmentProgressSink;
use tddy_ssh_key::{
    AskpassOutcome, KeyLifetime, KeyLoading, KeyOperation, KeyPrompting, KeySite,
    OperatorPassphrase, PassphraseRequest, PromptContext, PromptWait,
};
use tddy_task::CancellationToken;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use tokio::time::Instant;

/// The daemon's default session start deadline.
const DEADLINE: Duration = Duration::from_secs(600);
/// The project's remote, reached over SSH.
const PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";
/// The target's git key, as its own `ssh -G` names it.
const THE_KEY: &str = "/home/dev/.ssh/id_ed25519";
/// The orchestrating session an agent tool's start acts for.
const ORCHESTRATOR: &str = "home-1";

/// The Coder workspace `remote-big`: its ssh config names [`THE_KEY`], which has a passphrase, and
/// its own agent answers but does not hold it.
fn remote_big_whose_key_is_locked() -> InMemoryShell {
    let target = InMemoryShell::new("remote-big");
    target.answers_when(|request| {
        let command = request.command.as_str();
        if command.contains("ssh -G") {
            Some(ExecOutput::succeeded(format!("{THE_KEY}\n")))
        } else if command.contains("ssh-keygen -y") {
            Some(ExecOutput::succeeded(format!(
                "locked {THE_KEY} SHA256:the-keys-fingerprint\n"
            )))
        } else if command.contains("for cand in") {
            Some(ExecOutput::succeeded(
                "agent /run/user/1000/ssh-agent.socket\n",
            ))
        } else if command.contains("ln -sfn") {
            Some(ExecOutput::succeeded(""))
        } else {
            None
        }
    });
    target
}

/// What the owner of the orchestrating session is asked about: the key, on the target.
fn the_subject() -> String {
    format!("{THE_KEY} on in-memory target remote-big")
}

/// The orchestrating session's owner, who never answers: each prompt ends, unanswered, when its
/// own wait does — as the daemon's prompt expires — and every wait it was given is recorded.
#[derive(Default)]
struct AnOwnerWhoNeverAnswers {
    waits: Mutex<Vec<Duration>>,
}

#[async_trait]
impl OperatorPassphrase for AnOwnerWhoNeverAnswers {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        self.waits
            .lock()
            .expect("the waits")
            .push(request.wait.ttl());
        tokio::time::sleep(request.wait.ttl()).await;
        AskpassOutcome::Expired
    }
}

/// How a key is loaded on the target.
fn loading_on_the_target() -> KeyLoading {
    KeyLoading {
        lifetime: KeyLifetime::default(),
        site: KeySite::Target,
    }
}

/// A start's progress, and the events it reported.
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

/// Settle `target`'s git key the way an agent tool's start does: asking `owner` through the
/// start's asker, which reports to `progress`, honours `cancel` and knows the start ends at
/// `expires_at`.
async fn an_agent_tools_start_settles_its_key(
    target: &InMemoryShell,
    owner: &AnOwnerWhoNeverAnswers,
    progress: &AttachmentProgressSink,
    cancel: &CancellationToken,
    expires_at: Instant,
) -> Result<(), Status> {
    let asker = StartKeyAsker::new(owner, progress, cancel, expires_at);
    tddy_ssh_key::settle_git_key(
        target,
        PROJECT_REMOTE,
        KeyPrompting::AskOperator {
            operator: "ada",
            asker: &asker,
            wait: PromptWait::MidSession,
            context: PromptContext {
                session_id: Some(ORCHESTRATOR.to_string()),
                operation: KeyOperation::Clone,
            },
        },
        &loading_on_the_target(),
    )
    .await
    .map(|_| ())
    .map_err(|refusal| refusal.status())
}

async fn nothing_to_undo(_: ()) {}

#[tokio::test(start_paused = true)]
async fn an_agent_tools_start_whose_passphrase_nobody_answers_fails_naming_the_key_before_its_deadline(
) {
    // Given an agent tool's start on remote-big, whose key is locked, under the default deadline,
    // and an owner who never answers
    let target = remote_big_whose_key_is_locked();
    let owner = AnOwnerWhoNeverAnswers::default();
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
                let (target, owner, cancel) = (&target, &owner, &cancel);
                async move {
                    an_agent_tools_start_settles_its_key(target, owner, &sink, cancel, expires_at)
                        .await
                }
            },
            nothing_to_undo,
        )
        .await
        .expect_err("nobody unlocked the key");

    // Then the start failed on the key — naming it and the machine — and before its deadline
    assert_eq!(
        (
            refused.code(),
            refused.message().contains("id_ed25519"),
            refused.message().contains("remote-big"),
            began.elapsed() < DEADLINE,
        ),
        (Code::FailedPrecondition, true, true, true),
        "{}",
        refused.message()
    );
}

#[tokio::test(start_paused = true)]
async fn a_start_waiting_on_a_passphrase_reports_the_key_unlock_step_naming_the_key() {
    // Given an agent tool's start on remote-big, whose key is locked, and an owner who never
    // answers
    let target = remote_big_whose_key_is_locked();
    let owner = AnOwnerWhoNeverAnswers::default();
    let (progress, mut reported) = a_start_progress();
    let cancel = CancellationToken::new();

    // When the start settles its key
    let _ = an_agent_tools_start_settles_its_key(
        &target,
        &owner,
        &progress,
        &cancel,
        Instant::now() + DEADLINE,
    )
    .await;

    // Then its progress said it was waiting for the passphrase of that key on that machine
    assert_eq!(
        the_phases_reported(&mut reported),
        vec![(
            Step::KeyUnlock as i32,
            Boundary::Begin as i32,
            format!("waiting for the passphrase of {}", the_subject()),
        )]
    );
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_start_stops_waiting_for_the_passphrase_at_once() {
    // Given an agent tool's start on remote-big waiting on a passphrase nobody answers
    let target = remote_big_whose_key_is_locked();
    let owner = AnOwnerWhoNeverAnswers::default();
    let (progress, _reported) = a_start_progress();
    let cancel = CancellationToken::new();
    let began = Instant::now();

    // When the start is cancelled five seconds in
    let canceller = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        canceller.cancel();
    });
    let refused =
        an_agent_tools_start_settles_its_key(&target, &owner, &progress, &cancel, began + DEADLINE)
            .await
            .expect_err("a cancelled start does not get its key");

    // Then it stopped waiting at the cancel, saying so and naming the key
    assert_eq!(
        (
            refused.message().contains("cancelled"),
            refused.message().contains("id_ed25519"),
            began.elapsed(),
        ),
        (true, true, Duration::from_secs(5)),
        "{}",
        refused.message()
    );
}
