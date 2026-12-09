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

use clap::Args;
use tddy_ssh_key::SshDestination;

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
    // TODO(agent-git-key): implement
    let _ = args;
    todo!("agent-git-key: parse_ssh_destination")
}

/// Settle the key with the session's host, then exec `ssh -o BatchMode=yes` with `args`. Returns
/// only when ssh could not be run or the key was refused: the exit code to leave with.
pub async fn run_git_ssh(args: GitSshArgs) -> i32 {
    // TODO(agent-git-key): implement
    let _ = args;
    todo!("agent-git-key: run_git_ssh")
}
