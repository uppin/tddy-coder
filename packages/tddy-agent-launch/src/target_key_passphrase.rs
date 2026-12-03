//! Loading a target session's git key into the target's own ssh-agent, with the passphrase the
//! operator types (`#target-key` 3/3).
//!
//! #1102's check refuses a start or resume whose key has a passphrase and is missing from the
//! target's agent ([`TargetKeyRefusal::NotLoaded`]). Here that refusal becomes a question for the
//! operator who is looking at the form, the only place they could answer it without logging into
//! the target:
//! 1. their passphrase prompt is raised ([`OperatorPassphrase`]);
//! 2. `ssh-add <key>` runs on the target with an askpass helper that reads one line from stdin,
//!    the passphrase travelling only on that command's stdin over the transport's pipes;
//! 3. a wrong passphrase is asked for again, up to [`MAX_PASSPHRASE_TRIES`].
//!
//! The decrypted key never leaves the target. The helper holds no secret. The passphrase is in no
//! argv, environment or file — and on Coder not in the one-shot's stdin file either, which is why
//! `ssh-add` runs through [`RemoteShell::exec_streamed`].
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md

use async_trait::async_trait;
use tddy_host_service::askpass::{AskpassEndpoint, AskpassOutcome, Passphrase};
use tddy_remote_shell::RemoteShell;
use tddy_rpc::Status;

use crate::target_git_key::TargetKeyRefusal;

/// How many passphrases the operator is asked for before the start is refused.
pub const MAX_PASSPHRASE_TRIES: usize = 3;

/// Who answers for a target key's passphrase: the operator whose start or resume it is.
#[async_trait]
pub trait OperatorPassphrase: Send + Sync {
    /// Ask `operator` (a GitHub user) for the passphrase of `subject`, and wait for the answer.
    async fn ask(&self, operator: &str, subject: &str) -> AskpassOutcome;
}

/// The daemon's askpass endpoint asks through its host prompts (`AskpassEndpoint::ask_operator`).
#[async_trait]
impl OperatorPassphrase for AskpassEndpoint {
    async fn ask(&self, operator: &str, subject: &str) -> AskpassOutcome {
        self.ask_operator(operator, subject).await
    }
}

/// Why `ssh-add` on the target did not load the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetKeyAddFailure {
    /// The passphrase did not unlock the key.
    WrongPassphrase,
    /// Anything else: the target's own words (a stderr tail), never the passphrase.
    Failed(String),
}

/// Load `key` (a private key file on the target) into the target's agent at `agent`, unlocked
/// with `passphrase`.
///
/// Writes the askpass helper `~/.ssh/tddy-askpass-stdin` (owner-only, no secret in it), then runs
/// `ssh-add` through the shell's streamed exec with `SSH_AUTH_SOCK=<agent>`,
/// `SSH_ASKPASS=<helper>`, `SSH_ASKPASS_REQUIRE=force` and `DISPLAY` set, writes the passphrase
/// and a newline to its stdin, and closes it.
pub async fn add_key_on_the_target(
    shell: &dyn RemoteShell,
    key: &str,
    agent: &str,
    passphrase: &Passphrase,
) -> Result<(), TargetKeyAddFailure> {
    let _ = (shell, key, agent, passphrase);
    todo!("#target-key 3/3: ssh-add on the target, the passphrase on stdin only")
}

/// Answer `refusal` with the operator: for a [`TargetKeyRefusal::NotLoaded`] key, ask `operator`
/// through `asker` and load the key into the target's agent, up to [`MAX_PASSPHRASE_TRIES`] times.
/// The subject is `<key> on <target>`. After a wrong passphrase it also says the previous one did
/// not unlock the key.
///
/// Every other refusal is returned as its own status, without asking: a key with no agent on the
/// target has nowhere to be loaded. A prompt nobody answers, and a third wrong passphrase, are
/// `FAILED_PRECONDITION` naming the key and the target.
pub async fn unlock_with_the_operator(
    shell: &dyn RemoteShell,
    refusal: &TargetKeyRefusal,
    operator: &str,
    asker: &dyn OperatorPassphrase,
) -> Result<(), Status> {
    let _ = (shell, refusal, operator, asker);
    todo!("#target-key 3/3: ask, load, retry")
}

/// Whether a start or resume whose target key is locked may ask the operator for its passphrase.
pub enum KeyPrompting<'a> {
    /// Nobody is at a form to answer — an agent tool's start: #1102's refusal is the answer.
    FailFast,
    /// Ask `operator` (the start's GitHub user) through `asker`.
    AskOperator {
        operator: &'a str,
        asker: &'a dyn OperatorPassphrase,
    },
}

/// Settle a start's or resume's git key on the target `shell` reaches, for `git_url`:
/// - a shell that forwards the operator's agent is not asked (#1102);
/// - otherwise the key is checked (`check_git_key_on_the_target`);
/// - a [`TargetKeyRefusal::NotLoaded`] refusal is answered with the operator when `prompting`
///   allows it ([`unlock_with_the_operator`]), and the key is checked again.
///
/// Anything else is the check's own status: `FAILED_PRECONDITION` naming the target, key and fix,
/// or `UNAVAILABLE` for a target that cannot be reached.
pub async fn settle_the_git_key_on_the_target(
    shell: &dyn RemoteShell,
    git_url: &str,
    prompting: KeyPrompting<'_>,
) -> Result<(), Status> {
    let _ = (shell, git_url, prompting);
    todo!("#target-key 3/3: check, ask, load, check again")
}
