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
use tddy_core::ssh_exec::shell_single_quote;
use tddy_host_service::askpass::{AskpassEndpoint, AskpassOutcome, Passphrase};
use tddy_remote_shell::{ExecRequest, FileMode, RemoteShell, ShellOutput, StreamedExec};
use tddy_rpc::Status;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::target_git_key::{check_git_key_on_the_target, TargetKeyCheckFailure, TargetKeyRefusal};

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

/// The askpass helper the target runs for `ssh-add`: it reads one line from its stdin and prints
/// it, exactly what ssh-add asks it for. ssh's prompt text — never a secret — is relayed on this
/// helper's stderr, so a passphrase ssh-add rejected is visible to the caller that read the
/// command's stderr: an OpenSSH that gives up silently otherwise leaves nothing to tell a
/// rejection from any other failure.
const ASKPASS_STDIN_HELPER: &str = "#!/bin/sh\n\
     IFS= read -r line\n\
     printf '%s\\n' \"$line\"\n\
     [ $# -gt 0 ] && printf '%s\\n' \"$*\" >&2\n";

/// The words in an ssh-add failure that say the passphrase it was given did not unlock the key.
const REJECTED_PASSPHRASE_MARKERS: [&str; 2] = ["bad passphrase", "incorrect passphrase"];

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
    let home = the_target_home(shell).await?;
    let helper = format!("{home}/.ssh/tddy-askpass-stdin");
    shell
        .write_file(
            &helper,
            ASKPASS_STDIN_HELPER.as_bytes(),
            FileMode::OwnerOnly,
        )
        .await
        .map_err(|error| TargetKeyAddFailure::Failed(error.to_string()))?;
    let command = format!(
        "chmod 700 {helper} && SSH_AUTH_SOCK={agent} SSH_ASKPASS={helper} \
         SSH_ASKPASS_REQUIRE=force DISPLAY=tddy ssh-add {key}",
        helper = shell_single_quote(&helper),
        agent = shell_single_quote(agent),
        key = shell_single_quote(key),
    );
    let mut streamed = shell
        .exec_streamed(&command)
        .await
        .map_err(|error| TargetKeyAddFailure::Failed(error.to_string()))?;
    // The passphrase travels only here: ssh-add's stdin, over the transport's pipes. Closing the
    // pipe is the EOF that ends the helper's one line.
    if let Err(error) = write_the_passphrase(&mut streamed, passphrase).await {
        return Err(TargetKeyAddFailure::Failed(format!(
            "writing the passphrase to ssh-add on the target: {error}"
        )));
    }
    // Both pipes are read to their end: a blocked one would hold ssh-add, and the tail of the
    // error stream is what a failure reports. The stdin half was already shut down; its handle is
    // let go before the waits, so nothing holds the command open.
    let StreamedExec {
        stdin,
        stdout,
        stderr,
        exit,
    } = streamed;
    drop(stdin);
    let (_, stderr, exit) = tokio::join!(read_to_end(stdout), read_to_end(stderr), exit.wait());
    let exit = match exit {
        Ok(exit) => exit,
        Err(error) => return Err(TargetKeyAddFailure::Failed(error.to_string())),
    };
    if exit == 0 {
        return Ok(());
    }
    let why = the_stderr_tail(&stderr);
    if REJECTED_PASSPHRASE_MARKERS
        .iter()
        .any(|marker| stderr.to_ascii_lowercase().contains(marker))
    {
        return Err(TargetKeyAddFailure::WrongPassphrase);
    }
    Err(TargetKeyAddFailure::Failed(why))
}

/// The login's `$HOME` on the target: where the helper is written. The `$HOME` the shell's own
/// environment carries, read once — a `~` expanded by this host would be the daemon's home.
async fn the_target_home(shell: &dyn RemoteShell) -> Result<String, TargetKeyAddFailure> {
    let output = shell
        .exec(ExecRequest::new(
            crate::remote_agent_launch::target_login_run("printf '%s\\n' \"$HOME\""),
        ))
        .await
        .map_err(|error| TargetKeyAddFailure::Failed(error.to_string()))?;
    if output.status != 0 {
        return Err(TargetKeyAddFailure::Failed(format!(
            "reading the login's $HOME on the target: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let home = String::from_utf8_lossy(&output.stdout).trim().to_string();
    // A relative home would put the helper who knows where: only an absolute one is a place.
    (home.starts_with('/')).then_some(home).ok_or_else(|| {
        TargetKeyAddFailure::Failed("the target's $HOME is not an absolute path".to_string())
    })
}

/// The passphrase and its newline into `ssh-add`'s stdin, then the EOF.
async fn write_the_passphrase(
    streamed: &mut StreamedExec,
    passphrase: &Passphrase,
) -> Result<(), std::io::Error> {
    streamed.stdin.write_all(passphrase.as_bytes()).await?;
    streamed.stdin.write_all(b"\n").await?;
    streamed.stdin.shutdown().await
}

async fn read_to_end(mut pipe: ShellOutput) -> String {
    let mut bytes = Vec::new();
    let _ = pipe.read_to_end(&mut bytes).await;
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The last lines of the target's own words — a few, so the report stays readable.
fn the_stderr_tail(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let skipped = lines.len().saturating_sub(5);
    let tail = lines[skipped..].join("; ");
    (tail.is_empty())
        .then_some("ssh-add exited without a word".to_string())
        .unwrap_or(tail)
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
