use std::path::Path;

use crate::outcome::Passphrase;
use tddy_core::ssh_exec::shell_single_quote;
use tddy_remote_shell::{ExecRequest, FileMode, RemoteShell, ShellOutput, StreamedExec};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// How many passphrases the operator is asked for before the start is refused.
pub const MAX_PASSPHRASE_TRIES: usize = 3;

/// Why `ssh-add` did not load the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAddFailure {
    /// The passphrase did not unlock the key.
    WrongPassphrase,
    /// Anything else: the machine's own words (a stderr tail), never the passphrase.
    Failed(String),
}

/// The askpass helper the machine runs for `ssh-add`: it reads one line from its stdin and prints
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

/// Where `ssh-add`'s askpass helper comes from on a load ([`load_the_key`]).
#[derive(Debug, Clone, Copy)]
pub(super) enum AskpassHelper<'a> {
    /// A target: the helper is written to the login's `~/.ssh/tddy-askpass-stdin`.
    WrittenToTheLogin,
    /// The daemon host: the installed `tddy-askpass` (a stdin relay), at this path. Nothing is
    /// written into the user's home.
    At(&'a Path),
}

/// Load `key` (a private key file on the machine `shell` reaches) into the agent at `agent` —
/// `None` leaves the agent to the `SSH_AUTH_SOCK` the shell's commands already see, the daemon
/// host's case — unlocked with `passphrase`, for `lifetime_seconds`.
///
/// Runs `ssh-add -t <lifetime_seconds>` through the shell's streamed exec with `SSH_AUTH_SOCK`
/// (a target), `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE=force` and `DISPLAY` set, and the passphrase
/// and a newline on its stdin. On a target the askpass helper is written to the login's
/// `~/.ssh/tddy-askpass-stdin` (owner-only, no secret in it); on the daemon host the helper is the
/// installed `tddy-askpass`, and nothing is written.
pub(super) async fn load_the_key(
    shell: &dyn RemoteShell,
    key: &str,
    agent: Option<&str>,
    helper: AskpassHelper<'_>,
    lifetime_seconds: u64,
    passphrase: &Passphrase,
) -> Result<(), KeyAddFailure> {
    let command = match helper {
        AskpassHelper::WrittenToTheLogin => {
            let home = the_target_home(shell).await?;
            let helper_path = format!("{home}/.ssh/tddy-askpass-stdin");
            shell
                .write_file(
                    &helper_path,
                    ASKPASS_STDIN_HELPER.as_bytes(),
                    FileMode::OwnerOnly,
                )
                .await
                .map_err(|error| KeyAddFailure::Failed(error.to_string()))?;
            let agent = agent.expect("a target load loads into the agent the check found");
            format!(
                "chmod 700 {helper} && SSH_AUTH_SOCK={agent} SSH_ASKPASS={helper} \
                 SSH_ASKPASS_REQUIRE=force DISPLAY=tddy ssh-add -t {lifetime_seconds} {key}",
                helper = shell_single_quote(&helper_path),
                agent = shell_single_quote(agent),
                key = shell_single_quote(key),
            )
        }
        AskpassHelper::At(askpass) => format!(
            "SSH_ASKPASS={askpass} SSH_ASKPASS_REQUIRE=force DISPLAY=tddy \
             ssh-add -t {lifetime_seconds} {key}",
            askpass = shell_single_quote(&askpass.display().to_string()),
            key = shell_single_quote(key),
        ),
    };
    add_with(shell, &command, passphrase).await
}

/// Load `key` (a private key file on the target) into the target's agent at `agent`, unlocked
/// with `passphrase`.
///
/// Writes the askpass helper `~/.ssh/tddy-askpass-stdin` (owner-only, no secret in it), then runs
/// `ssh-add` through the shell's streamed exec with `SSH_AUTH_SOCK=<agent>`,
/// `SSH_ASKPASS=<helper>`, `SSH_ASKPASS_REQUIRE=force` and `DISPLAY` set, writes the passphrase
/// and a newline to its stdin, and closes it.
///
/// The `#target-key` route's load: no `-t`, the key stays until the agent forgets it. The
/// `#key-unlock` loader loads with a lifetime instead ([`load_the_key`]).
pub async fn add_key_on_the_target(
    shell: &dyn RemoteShell,
    key: &str,
    agent: &str,
    passphrase: &Passphrase,
) -> Result<(), KeyAddFailure> {
    let home = the_target_home(shell).await?;
    let helper = format!("{home}/.ssh/tddy-askpass-stdin");
    shell
        .write_file(
            &helper,
            ASKPASS_STDIN_HELPER.as_bytes(),
            FileMode::OwnerOnly,
        )
        .await
        .map_err(|error| KeyAddFailure::Failed(error.to_string()))?;
    let command = format!(
        "chmod 700 {helper} && SSH_AUTH_SOCK={agent} SSH_ASKPASS={helper} \
         SSH_ASKPASS_REQUIRE=force DISPLAY=tddy ssh-add {key}",
        helper = shell_single_quote(&helper),
        agent = shell_single_quote(agent),
        key = shell_single_quote(key),
    );
    add_with(shell, &command, passphrase).await
}

/// Run one `ssh-add` command line through the shell's streamed exec, the passphrase travelling
/// only on its stdin, and read its verdict.
async fn add_with(
    shell: &dyn RemoteShell,
    command: &str,
    passphrase: &Passphrase,
) -> Result<(), KeyAddFailure> {
    let mut streamed = shell
        .exec_streamed(command)
        .await
        .map_err(|error| KeyAddFailure::Failed(error.to_string()))?;
    // The passphrase travels only here: ssh-add's stdin, over the transport's pipes. Closing the
    // pipe is the EOF that ends the helper's one line.
    if let Err(error) = write_the_passphrase(&mut streamed, passphrase).await {
        return Err(KeyAddFailure::Failed(format!(
            "writing the passphrase to ssh-add: {error}"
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
        Err(error) => return Err(KeyAddFailure::Failed(error.to_string())),
    };
    if exit == 0 {
        return Ok(());
    }
    let why = the_stderr_tail(&stderr);
    if REJECTED_PASSPHRASE_MARKERS
        .iter()
        .any(|marker| stderr.to_ascii_lowercase().contains(marker))
    {
        return Err(KeyAddFailure::WrongPassphrase);
    }
    Err(KeyAddFailure::Failed(why))
}

/// The login's `$HOME` on the target: where the helper is written. The `$HOME` the shell's own
/// environment carries, read once — a `~` expanded by this host would be the daemon's home.
async fn the_target_home(shell: &dyn RemoteShell) -> Result<String, KeyAddFailure> {
    let output = shell
        .exec(ExecRequest::new(crate::login_run::target_login_run(
            "printf '%s\\n' \"$HOME\"",
        )))
        .await
        .map_err(|error| KeyAddFailure::Failed(error.to_string()))?;
    if output.status != 0 {
        return Err(KeyAddFailure::Failed(format!(
            "reading the login's $HOME on the target: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let home = String::from_utf8_lossy(&output.stdout).trim().to_string();
    // A relative home would put the helper who knows where: only an absolute one is a place.
    (home.starts_with('/')).then_some(home).ok_or_else(|| {
        KeyAddFailure::Failed("the target's $HOME is not an absolute path".to_string())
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

/// The last lines of the machine's own words — a few, so the report stays readable.
fn the_stderr_tail(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let skipped = lines.len().saturating_sub(5);
    let tail = lines[skipped..].join("; ");
    if tail.is_empty() {
        "ssh-add exited without a word".to_string()
    } else {
        tail
    }
}
