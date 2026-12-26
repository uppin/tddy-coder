//! The session pointer of a daemon-launched CLI agent (`#agent-tools 17/19`): how a `tddy-tools`
//! the agent runs from its own shell — `tddy-tools submit`, `transition`, `ask`, `notify` — finds its
//! session when the agent process is given no `TDDY_*` variable.
//!
//! The generic CLI launch hands a managed workflow's `TDDY_SOCKET` (with `TDDY_SESSION_DIR` and
//! `TDDY_REPO_DIR`) to the agent's tool server registration only, and the operator-notify session
//! (`session_activity::notify_env`) to nobody. Both are written instead as the session pointer
//! ([`tddy_core::session_pointer::SessionPointer`]) under `<tddy_home>` —
//! `<session_dir>/session.json` on this host, `$HOME/.tddy/sessions/<session_id>/session.json` on
//! an ssh target — and exposed to the agent through a per-session `bin/tddy-tools` wrapper on its
//! `PATH` (`#session-isolation` 4/5). Nothing is written into the worktree, and no upward walk
//! finds the pointer (`packages/tddy-tools/docs/session-resolution.md`).
//!
//! Lifecycle: written at every start and resume (a stale one is replaced), kept while the agent
//! runs, removed when the agent exits ([`removing_session_pointer_on_exit`]) and when the session is
//! deleted ([`remove_session_pointer`]). An ssh session's pointer is written on its target through
//! the remote-shell port. A jailed session writes none: its agent's shell commands run on this
//! host through the Shell relay, whose environment already carries the session
//! (`JailedSession::session_env`), and a pointer copied into the jail would name a host socket the
//! jail cannot reach.

use std::path::{Path, PathBuf};

use tddy_cli_sessions::cli_session_manager::ExitHook;
use tddy_core::session_pointer::{
    write_session_tools_wrapper_on, SessionPointer, SessionPointerOwner, SESSION_POINTER_FILENAME,
    SESSION_TOOLS_BIN_SUBDIR,
};
use tddy_rpc::Status;

use tddy_remote_shell::{ExecRequest, RemoteShell, RemoteShellError, SshShell};

use crate::slot_files_over_shell::place_session_pointer_through;
use tddy_core::ssh_exec::shell_single_quote;

/// The pointer holds the agent's hook token: owner-only, as a headless turn writes it.
const OWNER_ONLY_FILE: u32 = 0o600;

/// The pointer of a launch in `worktree` whose wiring gave its tool server `tool_server_env` (a
/// managed workflow's `TDDY_SOCKET`, `TDDY_SESSION_DIR`, `TDDY_REPO_DIR`) and its operator notify
/// `notify`. `None` when neither names anything: the agent's `tddy-tools` has no session to reach.
pub(crate) fn session_pointer_of(
    tool_server_env: &[(String, String)],
    notify: Vec<(String, String)>,
    worktree: &Path,
) -> Option<SessionPointer> {
    let named = |name: &str| {
        tool_server_env
            .iter()
            .find(|(set, value)| set == name && !value.is_empty())
            .map(|(_, value)| PathBuf::from(value))
    };
    let socket = named("TDDY_SOCKET");
    if socket.is_none() && notify.is_empty() {
        return None;
    }
    Some(SessionPointer {
        socket,
        repo_dir: named("TDDY_REPO_DIR").unwrap_or_else(|| worktree.to_path_buf()),
        session_dir: named("TDDY_SESSION_DIR"),
        remote: tool_server_env
            .iter()
            .filter(|(name, _)| name.starts_with("TDDY_REMOTE_"))
            .cloned()
            .collect(),
        notify: notify.into_iter().collect(),
        // The daemon that launched the agent owns the pointer; on an ssh target the agent's own
        // pid replaces it once the agent has started ([`record_remote_owner`]).
        owner: Some(SessionPointerOwner::this_process()),
    })
}

/// The host a session's agent runs on, and so where its pointer lives (`#agent-tools 21/28`).
#[derive(Clone)]
pub(crate) enum PointerHost {
    /// This host.
    Local,
    /// A target reached through the remote-shell port's ssh transport.
    Ssh { shell: SshShell },
    /// A target reached through the remote-shell port, by whichever transport reaches it.
    Remote {
        shell: std::sync::Arc<dyn RemoteShell>,
    },
    /// This host, where the agent runs as another OS user than this daemon's (a supervised host):
    /// the pointer and its wrapper live in that user's own session home
    /// (`~/.tddy/sessions/<id>`), written and removed as that user through their shell.
    AsUser(crate::agent_session_home::UserSessionHome),
}

impl PointerHost {
    /// The host of a session whose worktree is on `remote_host` (its `ssh_config_host`), reached
    /// through the `ssh` on `PATH`; this host when it names none.
    pub(crate) fn of(remote_host: Option<&str>) -> Self {
        match remote_host.filter(|alias| !alias.trim().is_empty()) {
            Some(alias) => PointerHost::Ssh {
                shell: SshShell::new(alias),
            },
            None => PointerHost::Local,
        }
    }

    /// The host of a session that ran on this host: the session user's own session home when it
    /// ran as another OS user on a supervised host, else this host plainly.
    pub(crate) fn of_local(
        fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
        os_user: &str,
        session_id: &str,
        session_dir: &Path,
    ) -> Self {
        match crate::agent_session_home::agent_session_home_for(
            fs,
            os_user,
            session_id,
            session_dir,
        ) {
            Ok(crate::agent_session_home::AgentSessionHome::User(home)) => {
                PointerHost::AsUser(home)
            }
            _ => PointerHost::Local,
        }
    }

    /// [`Self::of`], reaching an ssh target through the ssh client `ssh`.
    #[allow(dead_code)]
    pub(crate) fn through(ssh: &Path, remote_host: Option<&str>) -> Self {
        match remote_host.filter(|alias| !alias.trim().is_empty()) {
            Some(alias) => PointerHost::Ssh {
                shell: SshShell::through(ssh.to_path_buf(), alias),
            },
            None => PointerHost::Local,
        }
    }
}

/// The status a failed remote-shell call is reported as.
fn remote_status(error: &RemoteShellError) -> Status {
    match error {
        RemoteShellError::TimedOut { .. } => Status::deadline_exceeded(error.to_string()),
        other => Status::internal(other.to_string()),
    }
}

/// A pointer a launch placed, and the host it is on: what its agent's exit removes, and whose
/// `bin` directory the agent's `PATH` carries.
#[derive(Clone)]
pub(crate) struct PlacedSessionPointer {
    pub(crate) path: PathBuf,
    /// The session's per-session tools `bin` directory: `<session_dir>/bin` on this host, the
    /// resolved target-absolute directory on a target. `None` when the launch placed no wrapper
    /// (a target with no `tddy-tools` to wrap): then the agent's `PATH` is left alone.
    pub(crate) bin_dir: Option<PathBuf>,
    pub(crate) host: PointerHost,
}

/// Where the pointer of a session in `session_dir` lives: `<session_dir>/session.json`, under
/// `<tddy_home>` — never in a repository.
pub(crate) fn session_pointer_path(session_dir: &Path) -> PathBuf {
    session_dir.join(SESSION_POINTER_FILENAME)
}

/// The session's per-session tools directory: `<session_dir>/bin`, home of the `tddy-tools`
/// wrapper the agent finds on its `PATH`.
pub(crate) fn session_tools_bin_dir(session_dir: &Path) -> PathBuf {
    session_dir.join(SESSION_TOOLS_BIN_SUBDIR)
}

/// What a pointer placement needs beyond the pointer: the session's directory on this host, its
/// id (the target-side home for a remote launch), and the resolved `tddy-tools` binary the local
/// wrapper execs.
pub(crate) struct PointerPlacement<'a> {
    pub(crate) session_dir: &'a Path,
    pub(crate) session_id: &'a str,
    pub(crate) real_tddy_tools: &'a Path,
}

/// Write `pointer` for `placement` on `host` — `<session_dir>/session.json` (owner-only) with its
/// `bin/tddy-tools` wrapper on this host, `$HOME/.tddy/sessions/<session_id>/session.json` with
/// its wrapper on a target — returning what to remove when the agent exits and what `bin` directory
/// the agent's `PATH` carries. `None` writes nothing.
pub(crate) async fn place_session_pointer(
    fs: &dyn tddy_fs_contract::Fs,
    pointer: Option<&SessionPointer>,
    placement: &PointerPlacement<'_>,
    host: &PointerHost,
) -> Result<Option<PlacedSessionPointer>, Status> {
    let Some(pointer) = pointer else {
        return Ok(None);
    };
    match host {
        PointerHost::Ssh { shell } => {
            let (path, bin_dir) =
                place_session_pointer_through(shell, pointer, placement.session_id).await?;
            Ok(Some(PlacedSessionPointer {
                path,
                bin_dir,
                host: host.clone(),
            }))
        }
        PointerHost::Remote { shell } => {
            let (path, bin_dir) =
                place_session_pointer_through(shell.as_ref(), pointer, placement.session_id)
                    .await?;
            Ok(Some(PlacedSessionPointer {
                path,
                bin_dir,
                host: host.clone(),
            }))
        }
        PointerHost::AsUser(home) => {
            let contents = serde_json::to_vec_pretty(pointer).map_err(|e| {
                Status::internal(format!("the session pointer cannot be encoded: {e}"))
            })?;
            let path = home
                .write_owner_only(SESSION_POINTER_FILENAME, &contents)
                .await?;
            let wrapper = tddy_core::session_pointer::render_session_tools_wrapper(
                &placement.real_tddy_tools.to_string_lossy(),
                &path.to_string_lossy(),
            );
            home.write_executable("bin/tddy-tools", wrapper.as_bytes())
                .await?;
            Ok(Some(PlacedSessionPointer {
                bin_dir: Some(home.dir().join(SESSION_TOOLS_BIN_SUBDIR)),
                path,
                host: host.clone(),
            }))
        }
        PointerHost::Local => {
            let path = place_session_pointer_locally(
                fs,
                pointer,
                placement.session_dir,
                placement.real_tddy_tools,
            )?;
            Ok(Some(PlacedSessionPointer {
                bin_dir: Some(session_tools_bin_dir(placement.session_dir)),
                path,
                host: PointerHost::Local,
            }))
        }
    }
}

/// The target-absolute path of `session_id`'s session pointer on the target `shell` reaches:
/// the same `$HOME/.tddy/sessions/<session_id>/session.json` the placement writes.
pub(crate) async fn target_session_pointer_path(
    shell: &dyn RemoteShell,
    session_id: &str,
) -> Result<PathBuf, Status> {
    if session_id.trim().is_empty() {
        return Err(Status::internal(
            "the session pointer has no session id naming its directory on the target".to_string(),
        ));
    }
    let tooling = crate::slot_files_over_shell::resolve_target_session_tooling(shell).await?;
    Ok(PathBuf::from(format!(
        "{}/.tddy/sessions/{}/session.json",
        tooling.home, session_id
    )))
}

/// Write `pointer` into `session_dir` on this host (owner-only, never git-excluded: the session
/// directory is under `<tddy_home>`) with the per-session `bin/tddy-tools` wrapper exec'ing
/// `real_tddy_tools`, returning the pointer path.
pub(crate) fn place_session_pointer_locally(
    fs: &dyn tddy_fs_contract::Fs,
    pointer: &SessionPointer,
    session_dir: &Path,
    real_tddy_tools: &Path,
) -> Result<PathBuf, Status> {
    let path = session_pointer_path(session_dir);
    let contents = serde_json::to_vec_pretty(pointer)
        .map_err(|e| Status::internal(format!("the session pointer cannot be encoded: {e}")))?;
    if let Some(dir) = path.parent() {
        fs.create_dir_all(dir)
            .map_err(|e| Status::internal(format!("failed to create {}: {e}", dir.display())))?;
    }
    fs.write_atomic(&path, &contents, Some(OWNER_ONLY_FILE))
        .map_err(|e| {
            Status::internal(format!(
                "failed to write the session pointer {}: {e}",
                path.display()
            ))
        })?;
    write_session_tools_wrapper_on(
        fs,
        &session_tools_bin_dir(session_dir),
        real_tddy_tools,
        &path,
    )
    .map_err(|e| {
        Status::internal(format!(
            "failed to write the session tools wrapper beside {}: {e}",
            path.display()
        ))
    })?;
    Ok(path)
}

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

/// Whether `worktree` lies in a git checkout — one of its own, or one of a directory above it. Only
/// a checkout can commit a session file, so only a checkout's `info/exclude` needs it: a session whose
/// worktree is no checkout at all (a peer given a plain directory, a resume in its session
/// directory) gets its hooks with nothing to exclude them from — the session's hooks directory
/// likewise (`session_hooks_worktree`). Refused when git cannot be run.
pub(crate) fn inside_a_git_checkout(worktree: &Path) -> Result<bool, Status> {
    tddy_git_exec::git_command()
        .expect("TDDY_GIT_BIN names a usable git")
        .arg("-C")
        .arg(worktree)
        .args(["rev-parse", "--git-common-dir"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(|e| {
            Status::internal(format!(
                "git could not be run to keep the session's files out of commits: {e}"
            ))
        })
}

/// Remove the session's pointer — `<session_dir>/session.json` on this host,
/// `$HOME/.tddy/sessions/<session_id>/session.json` on a target — if any: the session is gone.
/// The wrapper beside it stays: a resume rewrites both, and the session directory goes with the
/// delete.
pub(crate) async fn remove_session_pointer(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    session_id: &str,
    host: &PointerHost,
) {
    match host {
        PointerHost::Local => {
            remove_pointer_file(fs, &session_pointer_path(session_dir));
        }
        PointerHost::AsUser(home) => {
            if let Err(status) = home.remove_all().await {
                log::warn!(
                    "could not remove the session home {} of session {session_id}: {}",
                    home.dir().display(),
                    status.message
                );
            }
        }
        PointerHost::Ssh { shell } => {
            remove_session_pointer_on_target(shell, shell.alias(), session_id).await;
        }
        PointerHost::Remote { shell } => {
            remove_session_pointer_on_target(
                shell.as_ref(),
                &shell.address().to_string(),
                session_id,
            )
            .await;
        }
    }
}

/// Remove `$HOME/.tddy/sessions/<session_id>/session.json` on the target: `$HOME` expands on the
/// target, so only the session id travels quoted.
async fn remove_session_pointer_on_target(shell: &dyn RemoteShell, alias: &str, session_id: &str) {
    let removed = shell
        .exec(ExecRequest::new(format!(
            "rm -f \"$HOME\"/.tddy/sessions/{}/session.json",
            shell_single_quote(session_id)
        )))
        .await;
    match removed {
        Err(e) => {
            log::warn!("could not remove the session pointer on {alias}: {e}");
        }
        Ok(output) if output.status != 0 => {
            log::warn!(
                "could not remove the session pointer on {alias}: the command exited with status {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(_) => {}
    }
}

/// Remove `placed`, on the host it is on.
pub(crate) async fn remove_placed_pointer(
    fs: &dyn tddy_fs_contract::Fs,
    placed: &PlacedSessionPointer,
) {
    let (shell, alias): (&dyn RemoteShell, String) = match &placed.host {
        PointerHost::Local => {
            remove_pointer_file(fs, &placed.path);
            return;
        }
        PointerHost::AsUser(home) => (home.shell().as_ref(), home.shell().address().to_string()),
        PointerHost::Ssh { shell } => (shell, shell.alias().to_string()),
        PointerHost::Remote { shell } => (shell.as_ref(), shell.address().to_string()),
    };
    let removed = shell
        .exec(ExecRequest::new(format!(
            "rm -f {}",
            shell_single_quote(&placed.path.to_string_lossy())
        )))
        .await;
    match removed {
        Err(e) => {
            log::warn!(
                "could not remove the session pointer {} on {alias}: {e}",
                placed.path.display()
            );
        }
        Ok(output) if output.status != 0 => {
            log::warn!(
                "could not remove the session pointer {} on {alias}: the command exited with status {}: {}",
                placed.path.display(),
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(_) => {}
    }
}

pub(crate) fn remove_pointer_file(fs: &dyn tddy_fs_contract::Fs, path: &Path) {
    if let Err(e) = fs.remove_file(path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            log::warn!(
                "could not remove the session pointer {}: {e}",
                path.display()
            );
        }
    }
}

/// `on_exit`, preceded by the removal of the pointer at `pointer` once the agent has exited. With
/// no pointer `on_exit` is returned unchanged — and so it is for an agent run `in_tmux` without an
/// exit hook of its own: a tmux pane is kept after its agent exits only for a hook that reads it,
/// and the pointer's removal is no reason to keep one. That pointer goes with the session's delete.
pub(crate) fn removing_session_pointer_on_exit(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    on_exit: Option<ExitHook>,
    pointer: Option<PlacedSessionPointer>,
    in_tmux: bool,
) -> Option<ExitHook> {
    let Some(pointer) = pointer else {
        return on_exit;
    };
    if in_tmux && on_exit.is_none() {
        return None;
    }
    Some(Box::new(move |capture| {
        Box::pin(async move {
            remove_placed_pointer(&*fs, &pointer).await;
            if let Some(on_exit) = on_exit {
                on_exit(capture).await;
            }
        })
    }))
}

#[cfg(test)]
mod cli_session_pointer_unit_tests;
