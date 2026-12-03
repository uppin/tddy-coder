//! Acceptance: a target key missing from the target's own agent is loaded with the passphrase the
//! operator types, which travels only on `ssh-add`'s stdin (`#target-key` 3/3).
//!
//! The target is this machine, through #1102's throwaway login: real `ssh-keygen` keys, a real
//! `ssh-agent`, real `ssh-add`. The operator is a scripted stand-in answering from a list, so what
//! is asked, how often and under which subject is what the tests read.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md

mod target_login_support;

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_agent_launch::target_git_key::{
    check_git_key_on_the_target, TargetGitKey, TargetKeyCheckFailure, TargetKeyRefusal,
};
use tddy_agent_launch::target_key_passphrase::{
    settle_the_git_key_on_the_target, unlock_with_the_operator, KeyPrompting, OperatorPassphrase,
    MAX_PASSPHRASE_TRIES,
};
use tddy_host_service::askpass::{AskpassOutcome, Passphrase};
use tddy_remote_shell::{
    ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCommand, RemoteShell,
    RemoteShellError, ShellAddress, StreamedExec,
};
use tddy_rpc::Code;

use target_login_support::{a_target_login, ALoginShell, ATargetLogin, Passphrase as KeyPass};

/// The project's remote, reached over SSH.
const PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";
/// The passphrase the target's key really has.
const THE_PASSPHRASE: &str = "correct horse";
/// The operator whose start it is, as their session resolves.
const ADA: &str = "ada";

// ---------------------------------------------------------------------------
// The operator
// ---------------------------------------------------------------------------

/// An operator who answers each passphrase prompt with the next of `answers` (`None` = never
/// answers), recording the subject of every prompt they were shown.
struct AnOperator {
    answers: Mutex<Vec<Option<&'static str>>>,
    asked: Mutex<Vec<(String, String)>>,
}

fn an_operator_answering(answers: &[Option<&'static str>]) -> AnOperator {
    AnOperator {
        answers: Mutex::new(answers.iter().rev().copied().collect()),
        asked: Mutex::new(Vec::new()),
    }
}

impl AnOperator {
    /// The subjects the operator was asked about, in order.
    fn subjects_asked(&self) -> Vec<String> {
        self.asked
            .lock()
            .expect("the asked list")
            .iter()
            .map(|(_, subject)| subject.clone())
            .collect()
    }

    /// Who was asked, in order.
    fn operators_asked(&self) -> Vec<String> {
        self.asked
            .lock()
            .expect("the asked list")
            .iter()
            .map(|(operator, _)| operator.clone())
            .collect()
    }
}

#[async_trait]
impl OperatorPassphrase for AnOperator {
    async fn ask(&self, operator: &str, subject: &str) -> AskpassOutcome {
        self.asked
            .lock()
            .expect("the asked list")
            .push((operator.to_string(), subject.to_string()));
        match self.answers.lock().expect("the answers").pop().flatten() {
            Some(answer) => AskpassOutcome::Answer(Passphrase::from_plaintext(answer.into())),
            None => AskpassOutcome::Expired,
        }
    }
}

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

/// The `NotLoaded` refusal #1102's check gives for `target`.
async fn the_refusal_for(target: &ATargetLogin) -> TargetKeyRefusal {
    match check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE).await {
        Err(TargetKeyCheckFailure::Refused(refusal @ TargetKeyRefusal::NotLoaded { .. })) => {
            refusal
        }
        other => panic!("expected a NotLoaded refusal, got {other:?}"),
    }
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
            .env("SSH_AUTH_SOCK", target.agent_socket())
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

/// The directory holding `target`'s whole login: its home and its runtime directory.
fn the_login_root_of(target: &ATargetLogin) -> std::path::PathBuf {
    Path::new(&target.agent_socket())
        .parent()
        .and_then(Path::parent)
        .expect("the agent socket lives in the login's runtime directory")
        .to_path_buf()
}

/// Every file under `dir` whose bytes contain `secret`.
fn files_holding(dir: &Path, secret: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if std::fs::read(&path)
                .map(|bytes| bytes.windows(secret.len()).any(|w| w == secret.as_bytes()))
                .unwrap_or(false)
            {
                found.push(path.to_string_lossy().into_owned());
            }
        }
    }
    found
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
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_key_missing_from_the_targets_agent_is_loaded_with_the_operators_passphrase() {
    // Given a target whose agent lacks its locked key, and an operator who knows the passphrase
    let target = a_target_whose_agent_lacks_the_key();
    let refusal = the_refusal_for(&target).await;
    let operator = an_operator_answering(&[Some(THE_PASSPHRASE)]);

    // When the refusal is answered with the operator
    unlock_with_the_operator(&target.shell(), &refusal, ADA, &operator)
        .await
        .unwrap_or_else(|status| panic!("the key is loaded: {}", status.message()));

    // Then ada was asked once about the key on its target, and the target's agent now holds it
    assert_eq!(
        (operator.operators_asked(), operator.subjects_asked()),
        (vec![ADA.to_string()], vec![the_subject_for(&target)])
    );
    assert!(the_agent_holds(&target, "id_ed25519"));
}

#[tokio::test]
async fn the_passphrase_reaches_the_target_on_stdin_only() {
    // Given a target recording every command line and every file written to it
    let target = a_target_whose_agent_lacks_the_key();
    let refusal = the_refusal_for(&target).await;
    let shell = ARecordingShell::over(&target);
    let operator = an_operator_answering(&[Some(THE_PASSPHRASE)]);

    // When the key is loaded
    unlock_with_the_operator(&shell, &refusal, ADA, &operator)
        .await
        .unwrap_or_else(|status| panic!("the key is loaded: {}", status.message()));

    // Then the passphrase was in no command line, no file written through the shell, and no file
    // left on the target
    let leaked: Vec<String> = shell
        .everything_but_stdin()
        .into_iter()
        .filter(|seen| seen.contains(THE_PASSPHRASE))
        .collect();
    assert_eq!(leaked, Vec::<String>::new());
    assert_eq!(
        files_holding(&the_login_root_of(&target), THE_PASSPHRASE),
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn a_wrong_passphrase_is_asked_for_again_saying_it_was_rejected() {
    // Given an operator who mistypes once
    let target = a_target_whose_agent_lacks_the_key();
    let refusal = the_refusal_for(&target).await;
    let operator = an_operator_answering(&[Some("correct hose"), Some(THE_PASSPHRASE)]);

    // When the refusal is answered with them
    unlock_with_the_operator(&target.shell(), &refusal, ADA, &operator)
        .await
        .unwrap_or_else(|status| panic!("the second answer loads the key: {}", status.message()));

    // Then the second prompt said the first passphrase did not unlock the key, and the key is held
    assert_eq!(
        operator.subjects_asked(),
        vec![
            the_subject_for(&target),
            format!(
                "{} (the previous passphrase did not unlock it)",
                the_subject_for(&target)
            ),
        ]
    );
    assert!(the_agent_holds(&target, "id_ed25519"));
}

#[tokio::test]
async fn three_wrong_passphrases_are_refused_naming_the_key_and_the_target() {
    // Given an operator who never types the right passphrase
    let target = a_target_whose_agent_lacks_the_key();
    let refusal = the_refusal_for(&target).await;
    let operator = an_operator_answering(&[Some("one"), Some("two"), Some("three"), Some("four")]);

    // When
    let refused = unlock_with_the_operator(&target.shell(), &refusal, ADA, &operator)
        .await
        .expect_err("no answer unlocks the key");

    // Then they were asked exactly the allowed number of times, and told which key on which target
    assert_eq!(operator.subjects_asked().len(), MAX_PASSPHRASE_TRIES);
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    assert!(
        said.contains(&target.key_path("id_ed25519")) && said.contains(&target.address()),
        "{said}"
    );
    assert!(!the_agent_holds(&target, "id_ed25519"));
}

#[tokio::test]
async fn an_unanswered_prompt_is_refused_naming_the_key_and_the_fix() {
    // Given an operator who never answers
    let target = a_target_whose_agent_lacks_the_key();
    let refusal = the_refusal_for(&target).await;
    let operator = an_operator_answering(&[None]);

    // When
    let refused = unlock_with_the_operator(&target.shell(), &refusal, ADA, &operator)
        .await
        .expect_err("nobody answered");

    // Then the start says nobody answered, and still names the way to load the key by hand
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    let ssh_add = format!("ssh-add {}", target.key_path("id_ed25519"));
    assert!(
        said.contains("nobody answered") && said.contains(&ssh_add),
        "{said}"
    );
}

#[tokio::test]
async fn a_start_that_fails_fast_is_never_asked_and_is_refused_naming_ssh_add() {
    // Given a target whose agent lacks its key, and an agent tool's start
    let target = a_target_whose_agent_lacks_the_key();

    // When the key is settled without anyone to ask
    let refused =
        settle_the_git_key_on_the_target(&target.shell(), PROJECT_REMOTE, KeyPrompting::FailFast)
            .await
            .expect_err("a locked key the agent lacks would need this machine");

    // Then #1102's refusal is the answer
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let ssh_add = format!("ssh-add {}", target.key_path("id_ed25519"));
    assert!(
        refused.message().contains(&ssh_add),
        "{}",
        refused.message()
    );
}

#[tokio::test]
async fn a_locked_key_on_a_target_with_no_agent_is_never_asked_about() {
    // Given a target whose locked key has nowhere to be loaded
    let target = a_target_login()
        .with_key("id_ed25519", KeyPass::Is(THE_PASSPHRASE))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"]);
    let operator = an_operator_answering(&[Some(THE_PASSPHRASE)]);

    // When a form start settles it
    let refused = settle_the_git_key_on_the_target(
        &target.shell(),
        PROJECT_REMOTE,
        KeyPrompting::AskOperator {
            operator: ADA,
            asker: &operator,
        },
    )
    .await
    .expect_err("no agent on the target can hold the key");

    // Then nobody was asked, and the start is told the target has no agent
    assert_eq!(operator.subjects_asked(), Vec::<String>::new());
    assert_eq!(refused.code(), Code::FailedPrecondition);
    assert!(
        refused.message().contains("ssh-agent"),
        "{}",
        refused.message()
    );
}

#[tokio::test]
async fn once_loaded_the_check_admits_the_key_from_the_targets_agent() {
    // Given a form start on a target whose agent lacks its key, and an operator who knows it
    let target = a_target_whose_agent_lacks_the_key();
    let operator = an_operator_answering(&[Some(THE_PASSPHRASE)]);

    // When the start settles the key
    settle_the_git_key_on_the_target(
        &target.shell(),
        PROJECT_REMOTE,
        KeyPrompting::AskOperator {
            operator: ADA,
            asker: &operator,
        },
    )
    .await
    .unwrap_or_else(|status| panic!("the key is settled: {}", status.message()));

    // Then the next check finds it in the target's own agent, with no question asked again
    let key = check_git_key_on_the_target(&target.shell(), PROJECT_REMOTE).await;
    assert_eq!(
        key.map_err(|failure| failure.to_string()),
        Ok(TargetGitKey::InTargetAgent {
            key: target.key_path("id_ed25519"),
            agent: target.agent_socket(),
        })
    );
    assert_eq!(operator.subjects_asked().len(), 1);
}
