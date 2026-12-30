//! Acceptance: a target key missing from the target's own agent is loaded with the passphrase the
//! operator answers, which travels only on `ssh-add`'s stdin (`#key-unlock` 1/7).
//!
//! The target is this machine, through #1102's throwaway login: real `ssh-keygen` keys, a real
//! `ssh-agent`, real `ssh-add`. The session's owner is a scripted stand-in answering from a list, so
//! what is asked, how often and under which subject is what the tests read.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-agent-key-loader-prd.md

mod target_login_support;

use std::process::Command;
use std::sync::Mutex;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_host_service::askpass::{AskpassOutcome, Passphrase};
use tddy_remote_shell::{
    ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCommand, RemoteShell,
    RemoteShellError, ShellAddress, StreamedExec,
};
use tddy_rpc::Code;
use tddy_ssh_key as key_loader;

use target_login_support::{a_target_login, ALoginShell, ATargetLogin, Passphrase as KeyPass};

/// The project's remote, reached over SSH.
const PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";
/// The passphrase the target's key really has.
const THE_PASSPHRASE: &str = "correct horse";
/// The operator whose start it is, as their session resolves.
const ADA: &str = "ada";

// ---------------------------------------------------------------------------
// The target
// ---------------------------------------------------------------------------

/// A target whose key `id_ed25519` has [`THE_PASSPHRASE`], with an agent of its own that does not
/// hold it yet.
fn a_target_whose_agent_lacks_the_key() -> ATargetLogin {
    a_target_login()
        .with_key("id_ed25519", KeyPass::Is(THE_PASSPHRASE))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent()
}

/// The subject the operator is asked about for `target`'s key: the key, on the target.
fn the_subject_for(target: &ATargetLogin) -> String {
    format!(
        "{} on ssh target {}",
        target.key_path("id_ed25519"),
        target.address()
    )
}

/// Whether `target`'s agent holds key `name`: its `.pub` fingerprint is among `ssh-add -l`'s.
fn the_agent_holds(target: &ATargetLogin, name: &str) -> bool {
    the_agent_at_holds(&target.agent_socket(), target, name)
}

/// Whether the agent listening at `socket` holds `target`'s key `name`.
fn the_agent_at_holds(socket: &str, target: &ATargetLogin, name: &str) -> bool {
    let fingerprint_of =
        |out: std::process::Output| String::from_utf8_lossy(&out.stdout).into_owned();
    let key = fingerprint_of(
        Command::new("ssh-keygen")
            .args(["-l", "-E", "sha256", "-f"])
            .arg(format!("{}.pub", target.key_path(name)))
            .output()
            .expect("ssh-keygen runs"),
    );
    let held = fingerprint_of(
        Command::new("ssh-add")
            .args(["-l", "-E", "sha256"])
            .env("SSH_AUTH_SOCK", socket)
            .output()
            .expect("ssh-add runs"),
    );
    let key_fingerprint = key
        .split_whitespace()
        .nth(1)
        .expect("a fingerprint")
        .to_string();
    held.contains(&key_fingerprint)
}

/// The target's shell, recording every command line it was given and every file written through it.
struct ARecordingShell {
    inner: ALoginShell,
    seen: Mutex<Vec<String>>,
}

impl ARecordingShell {
    fn over(target: &ATargetLogin) -> Self {
        Self {
            inner: target.shell(),
            seen: Mutex::new(Vec::new()),
        }
    }

    fn note(&self, what: impl Into<String>) {
        self.seen.lock().expect("the record").push(what.into());
    }

    /// Everything that crossed the transport other than a command's stdin.
    fn everything_but_stdin(&self) -> Vec<String> {
        self.seen.lock().expect("the record").clone()
    }
}

#[async_trait]
impl RemoteShell for ARecordingShell {
    fn address(&self) -> ShellAddress {
        self.inner.address()
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.note(request.command.clone());
        self.inner.exec(request).await
    }

    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        self.note(request.command.clone());
        self.inner.exec_observed(request, observer).await
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        self.note(command);
        self.inner.exec_streamed(command).await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.note(command);
        self.inner.interactive(command)
    }

    async fn write_file(
        &self,
        path: &str,
        bytes: &[u8],
        mode: FileMode,
    ) -> Result<(), RemoteShellError> {
        self.note(format!("{path}: {}", String::from_utf8_lossy(bytes)));
        self.inner.write_file(path, bytes, mode).await
    }
}

// ---------------------------------------------------------------------------
// The key loader (`#key-unlock` 1/7): the same target, through `tddy_ssh_key`
// ---------------------------------------------------------------------------

/// The session the loader's prompts are about.
const SESSION: &str = "s-1";

/// What one request to [`AnOwner`] carried, minus the borrowed parts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AskedFor {
    operator: String,
    subject: String,
    wait: key_loader::PromptWait,
    context: key_loader::PromptContext,
}

/// The session's owner, answering the loader's prompts with the next of `answers` (`None` =
/// never answers), recording every request whole.
struct AnOwner {
    answers: Mutex<Vec<Option<&'static str>>>,
    asked: Mutex<Vec<AskedFor>>,
}

fn an_owner_answering(answers: &[Option<&'static str>]) -> AnOwner {
    AnOwner {
        answers: Mutex::new(answers.iter().rev().copied().collect()),
        asked: Mutex::new(Vec::new()),
    }
}

impl AnOwner {
    fn requests(&self) -> Vec<AskedFor> {
        self.asked.lock().expect("the asked list").clone()
    }
}

#[async_trait]
impl key_loader::OperatorPassphrase for AnOwner {
    async fn ask(&self, request: key_loader::PassphraseRequest<'_>) -> AskpassOutcome {
        self.asked.lock().expect("the asked list").push(AskedFor {
            operator: request.operator.to_string(),
            subject: request.subject.to_string(),
            wait: request.wait,
            context: request.context.clone(),
        });
        match self.answers.lock().expect("the answers").pop().flatten() {
            Some(answer) => AskpassOutcome::Answer(Passphrase::from_plaintext(answer.into())),
            None => AskpassOutcome::Expired,
        }
    }
}

/// Ask `owner` at a start, about this session's start clone.
fn asking_at_start(owner: &AnOwner) -> key_loader::KeyPrompting<'_> {
    asking(
        owner,
        key_loader::PromptWait::AtStart,
        key_loader::KeyOperation::Clone,
    )
}

fn asking(
    owner: &AnOwner,
    wait: key_loader::PromptWait,
    operation: key_loader::KeyOperation,
) -> key_loader::KeyPrompting<'_> {
    key_loader::KeyPrompting::AskOperator {
        operator: ADA,
        asker: owner,
        wait,
        context: key_loader::PromptContext {
            session_id: Some(SESSION.to_string()),
            operation,
        },
    }
}

/// Loading on a target, kept for `lifetime`.
fn loading_on_the_target_for(lifetime: key_loader::KeyLifetime) -> key_loader::KeyLoading {
    key_loader::KeyLoading {
        lifetime,
        site: key_loader::KeySite::Target,
    }
}

/// The `ssh-add` command lines `shell` ran that load a key (not the `-l` listings).
fn the_loads_run_on(shell: &ARecordingShell) -> Vec<String> {
    shell
        .everything_but_stdin()
        .into_iter()
        .filter(|seen| seen.contains("ssh-add") && !seen.contains("ssh-add -l"))
        .collect()
}

#[tokio::test]
async fn a_target_load_carries_the_lifetime_too() {
    // Given a target whose agent lacks its locked key, an owner who knows the passphrase, and no
    // lifetime configured
    let target = a_target_whose_agent_lacks_the_key();
    let shell = ARecordingShell::over(&target);
    let owner = an_owner_answering(&[Some(THE_PASSPHRASE)]);

    // When the start settles its git key
    let settled = key_loader::settle_git_key(
        &shell,
        PROJECT_REMOTE,
        asking_at_start(&owner),
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await;

    // Then the key is in the target's agent, loaded for the default eight hours
    assert!(
        matches!(settled, Ok(key_loader::GitKey::InAgent { .. })),
        "{settled:?}"
    );
    assert!(the_agent_holds(&target, "id_ed25519"));
    let loads = the_loads_run_on(&shell);
    assert!(
        loads.len() == 1 && loads[0].contains("ssh-add -t 28800 "),
        "one load, for 28800 seconds: {loads:?}"
    );
}

#[tokio::test]
async fn a_configured_lifetime_reaches_ssh_add_in_seconds() {
    // Given a daemon configured to keep loaded keys for half an hour
    let target = a_target_whose_agent_lacks_the_key();
    let shell = ARecordingShell::over(&target);
    let owner = an_owner_answering(&[Some(THE_PASSPHRASE)]);
    let half_an_hour = key_loader::KeyLifetime::from_config_seconds(Some(1800));

    // When the key is settled
    key_loader::settle_git_key(
        &shell,
        PROJECT_REMOTE,
        asking_at_start(&owner),
        &loading_on_the_target_for(half_an_hour),
    )
    .await
    .unwrap_or_else(|refusal| panic!("the key is loaded: {refusal:?}"));

    // Then ssh-add was told 1800 seconds
    let loads = the_loads_run_on(&shell);
    assert!(
        loads.len() == 1 && loads[0].contains("ssh-add -t 1800 "),
        "{loads:?}"
    );
}

#[tokio::test]
async fn the_owner_is_asked_with_the_wait_and_the_context_of_the_operation() {
    // Given a running session whose agent's git needs the target's locked key
    let target = a_target_whose_agent_lacks_the_key();
    let owner = an_owner_answering(&[Some(THE_PASSPHRASE)]);

    // When the key is settled mid-session
    key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        asking(
            &owner,
            key_loader::PromptWait::MidSession,
            key_loader::KeyOperation::AgentGit,
        ),
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await
    .unwrap_or_else(|refusal| panic!("the key is loaded: {refusal:?}"));

    // Then ada was asked once, about the key on its target, with the mid-session wait and the
    // session's agent git as the reason
    assert_eq!(
        owner.requests(),
        vec![AskedFor {
            operator: ADA.to_string(),
            subject: the_subject_for(&target),
            wait: key_loader::PromptWait::MidSession,
            context: key_loader::PromptContext {
                session_id: Some(SESSION.to_string()),
                operation: key_loader::KeyOperation::AgentGit,
            },
        }]
    );
}

#[tokio::test]
async fn a_key_that_opens_without_a_passphrase_is_never_asked_about() {
    // Given a target whose key has no passphrase
    let target = a_target_login()
        .with_key("id_ed25519", KeyPass::None)
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent();
    let shell = ARecordingShell::over(&target);
    let owner = an_owner_answering(&[Some(THE_PASSPHRASE)]);

    // When the key is settled
    let settled = key_loader::settle_git_key(
        &shell,
        PROJECT_REMOTE,
        asking_at_start(&owner),
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await;

    // Then it is admitted as it is: nobody was asked and nothing was loaded
    assert_eq!(
        settled,
        Ok(key_loader::GitKey::NoPassphrase {
            key: target.key_path("id_ed25519")
        })
    );
    assert_eq!(owner.requests(), Vec::<AskedFor>::new());
    assert_eq!(the_loads_run_on(&shell), Vec::<String>::new());
}

#[tokio::test]
async fn an_unanswered_loader_prompt_fails_naming_the_key_and_the_fix() {
    // Given an owner who never answers
    let target = a_target_whose_agent_lacks_the_key();
    let owner = an_owner_answering(&[None]);

    // When the key is settled
    let refused = key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        asking_at_start(&owner),
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await
    .expect_err("nobody answered");

    // Then it is refused as unanswered, as a precondition naming the key — never a manual ssh-add
    assert!(
        matches!(refused, key_loader::KeyRefusal::Unanswered { .. }),
        "{refused:?}"
    );
    let status = refused.status();
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert!(
        status.message().contains(&target.key_path("id_ed25519"))
            && !status.message().contains("ssh-add"),
        "names the key, never a manual ssh-add: {}",
        status.message()
    );
}

#[tokio::test]
async fn three_wrong_passphrases_are_refused_and_none_of_them_is_repeated() {
    // Given an owner who mistypes every time
    const WRONG: &str = "not the passphrase";
    let target = a_target_whose_agent_lacks_the_key();
    let owner = an_owner_answering(&[Some(WRONG), Some(WRONG), Some(WRONG), Some(WRONG)]);

    // When the key is settled
    let refused = key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        asking_at_start(&owner),
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await
    .expect_err("no passphrase unlocked the key");

    // Then the owner was asked exactly three times, the refusal says so, and never repeats what
    // was typed
    assert_eq!(owner.requests().len(), key_loader::MAX_PASSPHRASE_TRIES);
    assert!(
        matches!(refused, key_loader::KeyRefusal::WrongPassphrases { .. }),
        "{refused:?}"
    );
    assert!(!refused.to_string().contains(WRONG), "{refused}");
    assert!(!the_agent_holds(&target, "id_ed25519"));
}

#[tokio::test]
async fn failing_fast_refuses_a_locked_key_as_not_loaded_without_asking() {
    // Given a target whose agent lacks its locked key, and nobody who could be asked
    let target = a_target_whose_agent_lacks_the_key();

    // When the key is settled failing fast
    let refused = key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        key_loader::KeyPrompting::FailFast,
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await
    .expect_err("a locked key with nobody to ask");

    // Then the refusal is the check's own: the key is not loaded — named, with no manual
    // `ssh-add` offered as the fix
    assert!(
        matches!(refused, key_loader::KeyRefusal::NotLoaded { .. }),
        "{refused:?}"
    );
    assert!(
        refused.to_string().contains(&target.key_path("id_ed25519"))
            && !refused.to_string().contains("ssh-add"),
        "{refused}"
    );
}

// ---------------------------------------------------------------------------
// The key unlocked inside a session start (n125)
// ---------------------------------------------------------------------------

/// A target whose key `id_ed25519` has [`THE_PASSPHRASE`] and which runs no ssh-agent at all.
fn a_target_without_an_agent() -> ATargetLogin {
    a_target_login()
        .with_key("id_ed25519", KeyPass::Is(THE_PASSPHRASE))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
}

/// The progress of a start, and what it reported.
fn a_start_progress() -> (
    tddy_session_files_api::api::attachment_progress::AttachmentProgressSink,
    tokio::sync::mpsc::UnboundedReceiver<
        Result<tddy_service_interface::proto::session::StartSessionEvent, tddy_rpc::Status>,
    >,
) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    (
        tddy_session_files_api::api::attachment_progress::AttachmentProgressSink::streaming(tx),
        rx,
    )
}

/// The `(step, boundary, detail)` of every phase a start reported.
fn the_phases_reported(
    rx: &mut tokio::sync::mpsc::UnboundedReceiver<
        Result<tddy_service_interface::proto::session::StartSessionEvent, tddy_rpc::Status>,
    >,
) -> Vec<(i32, i32, String)> {
    use tddy_service_interface::proto::session::start_session_event::Event;
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|item| match item.ok()?.event? {
            Event::Phase(phase) => Some((phase.step, phase.boundary, phase.detail)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn an_answered_passphrase_is_loaded_into_the_targets_agent_and_the_key_unlock_step_ends() {
    use tddy_service_interface::proto::session::start_phase::{Boundary, Step};

    // Given an agent tool's start on a target whose agent lacks its locked key, and an owner who
    // answers with the passphrase
    let target = a_target_whose_agent_lacks_the_key();
    let owner = an_owner_answering(&[Some(THE_PASSPHRASE)]);
    let (progress, mut reported) = a_start_progress();
    let cancel = tokio_util::sync::CancellationToken::new();
    let asker = tddy_agent_launch::start_key_unlock::StartKeyAsker::new(
        &owner,
        &progress,
        &cancel,
        tokio::time::Instant::now() + std::time::Duration::from_secs(600),
    );

    // When the start settles its git key through the start's asker
    let settled = key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        key_loader::KeyPrompting::AskOperator {
            operator: ADA,
            asker: &asker,
            wait: key_loader::PromptWait::MidSession,
            context: key_loader::PromptContext {
                session_id: Some("home-1".to_string()),
                operation: key_loader::KeyOperation::Clone,
            },
        },
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await;

    // Then tddy loaded the key into the target's own agent, and the start reported the wait as
    // its key-unlock step — naming the key — and its end
    assert!(
        matches!(settled, Ok(key_loader::GitKey::InAgent { .. })),
        "{settled:?}"
    );
    assert!(the_agent_holds(&target, "id_ed25519"));
    assert_eq!(
        the_phases_reported(&mut reported),
        vec![
            (
                Step::KeyUnlock as i32,
                Boundary::Begin as i32,
                format!("waiting for the passphrase of {}", the_subject_for(&target)),
            ),
            (Step::KeyUnlock as i32, Boundary::End as i32, String::new()),
        ]
    );
}

#[tokio::test]
async fn a_target_without_an_agent_gets_one_started_and_the_answered_key_loaded_into_it() {
    // Given a target that runs no ssh-agent, and an owner who answers with the passphrase
    let target = a_target_without_an_agent();
    let owner = an_owner_answering(&[Some(THE_PASSPHRASE)]);

    // When a start settles its git key there, asking the owner
    let settled = key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        asking_at_start(&owner),
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await;

    // Then tddy started an agent at ~/.ssh/agent.sock, loaded the answered key into it, and the
    // session's commands find it at the stable link — nobody ran anything on the target by hand
    let started_agent = target.home_agent_socket();
    assert_eq!(
        settled,
        Ok(key_loader::GitKey::InAgent {
            key: target.key_path("id_ed25519"),
            agent: started_agent.clone(),
        })
    );
    assert!(the_agent_at_holds(&started_agent, &target, "id_ed25519"));
    assert_eq!(target.stable_link(), Some(started_agent));
}

#[tokio::test]
async fn failing_fast_on_a_target_without_an_agent_starts_no_agent() {
    // Given a target that runs no ssh-agent, and nobody who could be asked
    let target = a_target_without_an_agent();

    // When a start settles its git key there, failing fast
    let refused = key_loader::settle_git_key(
        &target.shell(),
        PROJECT_REMOTE,
        key_loader::KeyPrompting::FailFast,
        &loading_on_the_target_for(key_loader::KeyLifetime::default()),
    )
    .await
    .expect_err("a locked key with no agent and nobody to ask");

    // Then the key is refused as needing an agent, and nothing was started on the target
    assert!(
        matches!(
            refused,
            key_loader::KeyRefusal::PassphraseWithoutAgent { .. }
        ),
        "{refused:?}"
    );
    assert!(
        !std::path::Path::new(&target.home_agent_socket()).exists(),
        "no agent was started"
    );
}
