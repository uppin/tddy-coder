//! `git-ssh`: the `GIT_SSH_COMMAND` a session's agent runs git with (`#key-unlock` 4/7).
//!
//! ```text
//! GIT_SSH_COMMAND="tddy-tools git-ssh"   # git then runs: tddy-tools git-ssh [-p 2222] git@host 'git-upload-pack …'
//! ```
//!
//! Before ssh runs, the wrapper asks the session's host (the toolcall socket, `TDDY_SOCKET`) to
//! make the key for that destination usable. A locked key missing from the agent is asked for —
//! the session's owner answers in their inbox, and the host loads it into the OS user's agent for
//! the configured lifetime — while the wrapper prints one line saying it waits. Then it execs
//! `ssh -o BatchMode=yes <git's arguments>`, which finds the key in the agent and asks nothing.
//!
//! The agent's process tree never holds a passphrase, an askpass helper or a prompt token. A
//! refusal, an expired or a cancelled prompt exits non-zero naming the key and the fix, and ssh
//! does not run.

use std::os::unix::process::CommandExt as _;

use clap::Args;
use tddy_ssh_key_api::api::SshDestination;
use tddy_toolcall_api::api::ssh_key::{SshKeyRequest, SshKeyResponse};

use crate::host_ports::host_ports;

/// `tddy-tools git-ssh` takes exactly what git passes to its `GIT_SSH_COMMAND`.
#[derive(Debug, Args)]
pub struct GitSshArgs {
    /// ssh's own arguments as git gives them: options, `[user@]host`, then the remote command.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<String>,
}

/// Where git's ssh is going: the host, and every option placed before it — the port (`-p`), the
/// user (`user@` becomes `-l user`), and any `-o`, `-i`, `-F`, `-4`/`-6` git or the caller added.
/// Everything after the host is the remote command and is not part of the destination.
pub fn parse_ssh_destination(args: &[String]) -> Result<SshDestination, String> {
    let mut options: Vec<String> = Vec::new();
    let mut index = 0;
    while let Some(argument) = args.get(index) {
        if !argument.starts_with('-') {
            // The first non-dashed argument is the destination host; what follows it is the
            // remote command, which the destination does not carry. A `user@` becomes `-l user`
            // after the caller's own options.
            let (host, user) = match argument.split_once('@') {
                Some((user, host)) if !user.is_empty() => (host, Some(user)),
                _ => (argument.as_str(), None),
            };
            let destination = SshDestination::to(host).with_options(&options);
            return Ok(match user {
                Some(user) => destination.with_options(["-l", user]),
                None => destination,
            });
        }
        options.push(argument.clone());
        if VALUE_TAKING_OPTIONS.contains(&argument.as_str()) {
            let value = args.get(index + 1).ok_or_else(|| {
                format!("the option {argument} takes a value, and git's ssh arguments name none")
            })?;
            options.push(value.clone());
            index += 1;
        }
        index += 1;
    }
    Err(
        "git's ssh arguments name no destination host: every argument is an option, and ssh \
         needs a [user@]host to connect to"
            .to_string(),
    )
}

/// The ssh options whose value is the *next* argument. Any other dashed argument (`-4`, `-6`,
/// `-A`, `-v`, clustered `-vv`, …) stands alone.
const VALUE_TAKING_OPTIONS: [&str; 20] = [
    "-b", "-c", "-D", "-E", "-e", "-F", "-i", "-I", "-J", "-L", "-l", "-m", "-O", "-o", "-p", "-Q",
    "-R", "-S", "-w", "-W",
];

/// How long the wrapper waits for the session host's first sign of life before saying it waits:
/// long enough that a local unix-socket round trip never beats it, short enough that a waiting
/// operator sees the line at once. The request itself is unary — the line is printed once,
/// however long the answer then takes.
const ANSWER_GRACE: std::time::Duration = std::time::Duration::from_millis(500);

/// The method the wrapper asks a session's daemon over its own-session path
/// ([`crate::notify_cli::NotifySession`]).
const SETTLE_OWN_SSH_KEY: &str = "SettleOwnSshKey";

/// Ask the session's daemon to settle the key, for a session whose agent runs on a target and has no
/// toolcall socket: `SettleOwnSshKey`, over the transport `tddy-tools notify` uses
/// ([`crate::notify_cli::NotifySession`]). With no deadline — the settle waits for the session's
/// owner to answer its passphrase prompt.
pub async fn request_ssh_key_over_the_daemon(
    session: &crate::notify_cli::NotifySession,
    request: &SshKeyRequest,
) -> SshKeyResponse {
    use prost::Message as _;

    let refused = |reason: String| SshKeyResponse::Refused { reason };
    let request = tddy_service_interface::proto::activity::SettleOwnSshKeyRequest {
        session_id: session.session_id.clone(),
        hook_token: session.hook_token.clone(),
        os_user: session.os_user.clone(),
        host: request.host.clone(),
        options: request.options.clone(),
    };
    let encoded = match session
        .transport
        .call_unbounded(SETTLE_OWN_SSH_KEY, request.encode_to_vec())
        .await
    {
        Ok(encoded) => encoded,
        Err(error) => {
            return refused(format!(
                "could not ask the session's daemon to unlock the SSH key: {error}"
            ));
        }
    };
    let answer = match tddy_service_interface::proto::activity::SettleOwnSshKeyResponse::decode(
        encoded.as_slice(),
    ) {
        Ok(answer) => answer,
        Err(error) => {
            return refused(format!(
                "could not ask the session's daemon to unlock the SSH key: {error}"
            ));
        }
    };
    match tddy_service_interface::proto::activity::OwnSshKeyOutcome::try_from(answer.outcome) {
        Ok(tddy_service_interface::proto::activity::OwnSshKeyOutcome::Ready) => {
            SshKeyResponse::Ready {
                agent_socket: Some(answer.agent_socket).filter(|socket| !socket.is_empty()),
            }
        }
        Ok(tddy_service_interface::proto::activity::OwnSshKeyOutcome::Refused) => {
            refused(answer.reason)
        }
        Ok(tddy_service_interface::proto::activity::OwnSshKeyOutcome::Expired) => {
            SshKeyResponse::Expired
        }
        Ok(tddy_service_interface::proto::activity::OwnSshKeyOutcome::Cancelled) => {
            SshKeyResponse::Cancelled
        }
        _ => refused("the daemon answered without a usable outcome".to_string()),
    }
}

/// Settle the key with the session's host, then exec `ssh -o BatchMode=yes` with `args`. Returns
/// only when ssh could not be run or the key was refused: the exit code to leave with.
pub async fn run_git_ssh(args: GitSshArgs) -> i32 {
    let destination = match parse_ssh_destination(&args.args) {
        Ok(destination) => destination,
        Err(reason) => {
            eprintln!("tddy: git-ssh: {reason}");
            return 2;
        }
    };

    // git's variant probe: before connecting, git runs its `GIT_SSH_COMMAND` with `-G` to tell an
    // openssh variant from `simple` (exit 0 means ports work). A config query connects to nothing
    // and needs no key, so it is answered by running ssh itself — and it must not settle, or a
    // probe would prompt the session's owner.
    if args.args.iter().any(|argument| argument == "-G") {
        return exec_ssh(&args.args, None);
    }

    let request = SshKeyRequest {
        host: destination.host.clone(),
        options: destination.options.clone(),
    };
    let answer = match std::env::var_os("TDDY_SOCKET").map(std::path::PathBuf::from) {
        // The session's host is the process the wrapper runs in: ask it over its toolcall socket.
        Some(socket) => {
            let ports = match host_ports() {
                Ok(ports) => ports,
                Err(error) => {
                    eprintln!("tddy: git-ssh: {error}");
                    return 2;
                }
            };
            await_the_answer(
                &destination.host,
                ports.toolcall.request_ssh_key(Some(&socket), &request),
            )
            .await
        }
        // No toolcall socket: this agent runs on a target, and its daemon is asked over the
        // session's own-session path, the way `tddy-tools notify` reaches it.
        None => {
            let session = match crate::notify_cli::NotifySession::from_lookup(|name| {
                std::env::var(name).ok()
            }) {
                Ok(session) => session,
                Err(error) => {
                    eprintln!("tddy: git-ssh: {error}");
                    return 2;
                }
            };
            await_the_answer(
                &destination.host,
                request_ssh_key_over_the_daemon(&session, &request),
            )
            .await
        }
    };

    match answer {
        SshKeyResponse::Ready { agent_socket } => exec_ssh(&args.args, agent_socket.as_deref()),
        SshKeyResponse::Refused { reason } => {
            eprintln!("tddy: git-ssh: {reason}");
            1
        }
        SshKeyResponse::Expired => {
            eprintln!(
                "tddy: git-ssh: nobody answered the session's passphrase prompt within the wait, \
                 so the key for {} is still locked; ask the session's owner to answer it in the \
                 session's inbox and retry the git command",
                destination.host
            );
            1
        }
        SshKeyResponse::Cancelled => {
            eprintln!(
                "tddy: git-ssh: the session's owner cancelled the prompt for {}'s SSH key, so the \
                 key is still locked; retry once it is answered in the session's inbox",
                destination.host
            );
            1
        }
    }
}

/// The ask both transports make, awaited the same way: when the answer outlives [`ANSWER_GRACE`],
/// the operator is told once that the wrapper is waiting, however long the answer then takes.
async fn await_the_answer(
    host: &str,
    ask: impl std::future::Future<Output = SshKeyResponse>,
) -> SshKeyResponse {
    tokio::pin!(ask);
    tokio::select! {
        answer = &mut ask => answer,
        _ = tokio::time::sleep(ANSWER_GRACE) => {
            eprintln!(
                "tddy: waiting for the session's owner to unlock the SSH key for {host} (see the \
                 session's inbox)"
            );
            ask.await
        }
    }
}

/// Replace this process with `ssh -o BatchMode=yes` and git's original arguments: ssh's exit
/// status and signals become the wrapper's, so git sees exactly what ssh would have reported.
fn exec_ssh(args: &[String], agent_socket: Option<&str>) -> i32 {
    let mut command = std::process::Command::new("ssh");
    command.arg("-o").arg("BatchMode=yes");
    if let Some(socket) = agent_socket.filter(|socket| !socket.is_empty()) {
        command.env("SSH_AUTH_SOCK", socket);
    }
    command.args(args);
    let error = command.exec();
    eprintln!("tddy: git-ssh: could not run ssh: {error}");
    127
}
