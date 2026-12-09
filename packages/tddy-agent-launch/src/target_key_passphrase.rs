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

use tddy_host_service::askpass::AskpassOutcome;
use tddy_remote_shell::RemoteShell;
use tddy_rpc::Status;

use crate::target_git_key::{check_git_key_on_the_target, TargetKeyCheckFailure, TargetKeyRefusal};

mod legacy_operator_passphrase;
use crate::key_settle::add_key_on_the_target;
use crate::key_settle::TargetKeyAddFailure;
use crate::key_settle::MAX_PASSPHRASE_TRIES;
pub use legacy_operator_passphrase::*;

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
    let TargetKeyRefusal::NotLoaded {
        target, key, agent, ..
    } = refusal
    else {
        return Err(refusal.status());
    };
    let mut subject = format!("{key} on {target}");
    for _ in 0..MAX_PASSPHRASE_TRIES {
        match asker.ask(operator, &subject).await {
            AskpassOutcome::Answer(passphrase) => {
                match add_key_on_the_target(shell, key, agent, &passphrase).await {
                    Ok(()) => return Ok(()),
                    Err(TargetKeyAddFailure::WrongPassphrase) => {
                        subject = format!(
                            "{key} on {target} (the previous passphrase did not unlock it)"
                        );
                    }
                    Err(TargetKeyAddFailure::Failed(why)) => {
                        return Err(Status::failed_precondition(format!(
                        "ssh-add could not load {key} into the agent at {agent} on {target}: {why}"
                    )));
                    }
                }
            }
            AskpassOutcome::Expired => {
                return Err(Status::failed_precondition(format!(
                    "nobody answered the passphrase for {key} on {target}; Fixes: \
                     ssh-add {key} on the target, or Forward my SSH agent (forward_ssh_agent)"
                )));
            }
            AskpassOutcome::Refused(reason) => {
                return Err(Status::failed_precondition(format!(
                    "the passphrase for {key} on {target} was not asked for: {reason}"
                )));
            }
        }
    }
    Err(Status::failed_precondition(format!(
        "{key} on {target} did not unlock with three passphrases; Fixes: ssh-add {key} on the \
         target, or Forward my SSH agent (forward_ssh_agent)"
    )))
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
    if shell.agent_forwarding() == tddy_remote_shell::AgentForwarding::On {
        // The session chose to depend on the machine it starts from: nothing runs on the target.
        return Ok(());
    }
    let refusal = match check_git_key_on_the_target(shell, git_url).await {
        Ok(_) => return Ok(()),
        Err(TargetKeyCheckFailure::Refused(refusal)) => refusal,
        Err(TargetKeyCheckFailure::Unreachable(error)) => {
            return Err(Status::unavailable(error.to_string()));
        }
    };
    match prompting {
        KeyPrompting::FailFast => Err(refusal.status()),
        KeyPrompting::AskOperator { operator, asker } => {
            unlock_with_the_operator(shell, &refusal, operator, asker).await?;
            check_git_key_on_the_target(shell, git_url)
                .await
                .map(|_| ())
                .map_err(|failure| failure.status())
        }
    }
}
