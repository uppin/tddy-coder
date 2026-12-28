//! The pid of a target agent, read back from its target as the session's remote owner.

use super::*;

/// Where the launch of `session_id` records its agent's pid on the target, relative to its
/// worktree: `.tddy/agents/<session id>.pid`, one file per session, so agents sharing a worktree
/// each keep their own. The launch writes it as `$$` before it `exec`s the agent, so it is the
/// agent's own pid; [`record_remote_owner`] reads and removes it.
pub fn remote_agent_pid_file(session_id: &str) -> PathBuf {
    Path::new(".tddy/agents").join(format!("{session_id}.pid"))
}

/// Where a target agent's pid is read from on the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RemoteAgentPid {
    /// The pid file the launch's command wrote before it `exec`d the agent
    /// ([`remote_agent_pid_file`]), at this path on the target: consumed when the owner is recorded.
    File(PathBuf),
    /// The pane of the tmux session of this name the agent runs in: the agent is the tmux
    /// server's child, so tmux, asked through the target's login shell, names its pid.
    TmuxPane(String),
}

impl RemoteAgentPid {
    /// A shell command that prints the agent's pid on the target, and exits non-zero while there is
    /// none to print.
    pub(crate) fn read_command(&self) -> String {
        match self {
            Self::File(path) => format!("cat {}", shell_single_quote(&path.to_string_lossy())),
            // `=<name>:` — the exact session, all of its panes. The agent's pane is the one the
            // session's creation started with a command; the placeholder pane it makes first runs
            // the default shell with no command, so keeping only the commanded panes never reads
            // the placeholder's pid — one a probe landing while the session is still being made
            // would lock onto, and the creation's `kill-window` would then kill, reading the
            // launch as the agent's death. While no commanded pane exists the grep matches
            // nothing and the command exits non-zero: not started yet.
            Self::TmuxPane(name) => crate::remote_agent_launch::target_login_run(&format!(
                "exec tmux list-panes -s -t {} -F '#{{?pane_start_command,#{{pane_pid}},}}' | grep -v '^$'",
                shell_single_quote(&format!("={name}:"))
            )),
        }
    }

    /// The `pid=…` assignment the owner record runs: the read, and for a pid file its removal —
    /// plus the removal of its now-empty parent directories, so the worktree keeps no trace of
    /// the pid file (`rmdir` only removes empty directories). A directory that is not empty is
    /// not an error: the whole record runs under `set -e`, so each `rmdir` carries its own
    /// `|| true` — `2>/dev/null` alone only hides the complaint, and the failure would still
    /// abort the owner record.
    fn consume_snippet(&self) -> String {
        match self {
            Self::File(path) => {
                let file = shell_single_quote(&path.to_string_lossy());
                let mut clear = format!("pid=$(cat {file}); rm -f {file};");
                if let Some(parent) = path.parent() {
                    clear.push_str(&format!(
                        " rmdir {} 2>/dev/null || true;",
                        shell_single_quote(&parent.to_string_lossy())
                    ));
                    if let Some(grandparent) = parent.parent() {
                        clear.push_str(&format!(
                            " rmdir {} 2>/dev/null || true;",
                            shell_single_quote(&grandparent.to_string_lossy())
                        ));
                    }
                }
                clear
            }
            Self::TmuxPane(_) => format!("pid=$({});", self.read_command()),
        }
    }
}

/// Once the agent has started on the target `placed` is on: one bounded command through the port
/// reads the target's own name for itself (`hostname`) and the pid of `session_id`'s agent
/// ([`remote_agent_pid_file`], which it removes), and rewrites the placed `pointer` owner-only
/// with that owner, which it returns. A pointer on this host is refused: the daemon that placed
/// it is its owner.
#[cfg(test)]
pub(crate) async fn record_remote_owner(
    placed: &PlacedSessionPointer,
    pointer: &SessionPointer,
    worktree: &Path,
    session_id: &str,
) -> Result<SessionPointerOwner, Status> {
    let pid = RemoteAgentPid::File(worktree.join(remote_agent_pid_file(session_id)));
    record_remote_owner_from(placed, pointer, &pid).await
}

/// [`record_remote_owner`], reading the agent's pid from `pid`: the owner record a launch makes.
pub(crate) async fn record_remote_owner_from(
    placed: &PlacedSessionPointer,
    pointer: &SessionPointer,
    pid: &RemoteAgentPid,
) -> Result<SessionPointerOwner, Status> {
    let (shell, alias): (&dyn RemoteShell, String) = match &placed.host {
        PointerHost::Ssh { shell } => (shell, shell.alias().to_string()),
        PointerHost::Remote { shell } => (shell.as_ref(), shell.address().to_string()),
        PointerHost::Local | PointerHost::AsUser(_) => {
            return Err(Status::failed_precondition(format!(
                "the session pointer {} is on this host: the daemon that placed it owns it",
                placed.path.display()
            )));
        }
    };
    // The pointer, without an owner, as compact JSON: the target appends the owner it read.
    let mut unowned = pointer.clone();
    unowned.owner = None;
    let body = serde_json::to_vec(&unowned)
        .map_err(|e| Status::internal(format!("the session pointer cannot be encoded: {e}")))?;
    let remote = format!(
        "set -e; umask 077; \
         {read_pid} host=$(hostname); \
         case \"$pid\" in ''|*[!0-9]*) echo \"the agent's pid file holds '$pid'\" >&2; exit 1;; esac; \
         case \"$host\" in ''|*[!A-Za-z0-9._-]*) echo \"the host name '$host' is not a plain name\" >&2; exit 1;; esac; \
         body=$(cat); \
         printf '%s,\"owner\":{{\"pid\":%s,\"host\":\"%s\"}}}}' \"${{body%?}}\" \"$pid\" \"$host\" > {file}.owned; \
         mv {file}.owned {file}; \
         echo \"$pid $host\"",
        read_pid = pid.consume_snippet(),
        file = shell_single_quote(&placed.path.to_string_lossy()),
    );
    let output = shell
        .exec(ExecRequest::new(remote).with_stdin(body))
        .await
        .map_err(|error| remote_status(&error))?
        .success_or_exited()
        .map_err(|error| remote_status(&error))?;
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    let unexpected = || {
        Status::internal(format!(
            "the target {alias} answered '{}' to the agent owner lookup",
            printed.trim()
        ))
    };
    let (pid, host) = printed.trim().split_once(' ').ok_or_else(unexpected)?;
    Ok(SessionPointerOwner {
        pid: pid.parse().map_err(|_| unexpected())?,
        host: host.to_string(),
    })
}
