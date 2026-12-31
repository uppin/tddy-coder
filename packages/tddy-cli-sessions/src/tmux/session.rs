use crate::process_start::ProcessStart;
use crate::tmux::allow_passthrough_args;
use crate::tmux::exact_target;
use crate::tmux::installed_tmux;
use crate::tmux::pane::{kept_pane_command, AGENT_PID_OPTION};
use crate::tmux::pane_env::{
    pane_command, remove_pane_env_file, write_pane_env_file, write_pane_env_file_via_shell,
    PaneEnvOwner,
};
use crate::tmux::pane_environment;
use crate::tmux::parse_set_clipboard;
use crate::tmux::reports_no_session;
use crate::tmux::run_tmux_as_user;
use crate::tmux::session_options::create_tddy_tmux_session;
use crate::tmux::set_clipboard_needs_enabling;
use crate::tmux::set_clipboard_on_args;
use crate::tmux::show_set_clipboard_args;
use crate::tmux::stderr_of;
use crate::tmux::TmuxError;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tddy_daemon_kernel_privilege::{resolve_pty_os_user, EffectiveIdentity};

/// How long a kept pane gets to run its agent; a start that takes longer has failed.
const KEPT_AGENT_START_LIMIT: Duration = Duration::from_secs(30);

/// How often a kept pane is read while it starts its agent.
const KEPT_AGENT_START_POLL: Duration = Duration::from_millis(10);

/// Start `argv` in a new detached tmux session `name` in `worktree`, as `os_user`, with `env` on the
/// pane, and return the agent's pid. The session is made with tddy's options
/// ([`create_tddy_tmux_session`]): `mouse on` and a `history-limit` of 10,000 lines in effect for the
/// agent's own pane, so the wheel works inside tmux as it does without it (`#term-buffer` 2/3).
///
/// A tmux pane inherits the *server's* environment, not a client's, so the pane's environment —
/// the target user's `HOME` and configured `PATH`, as a PTY child run as that user gets them, with
/// `env` on top — is written to a `0600` file under `session_dir` that the pane sources, deletes and
/// replaces with `argv` ([`pane_env`]). No value is on tmux's argv. A start that fails removes the
/// file itself.
///
/// `remain_on_exit` keeps the pane — dead, with its final screen — after the agent exits, so an
/// exit hook can read it with [`capture_final_screen`] (`#tmux-agent` 3/3); the hook's owner then
/// ends the session with [`kill_tmux_session`]. Such a pane ends only once tmux has read everything
/// the agent printed ([`crate::tmux::pane`]).
pub fn start_agent_tmux_session(start: &AgentTmuxStart<'_>) -> Result<u32, TmuxError> {
    let AgentTmuxStart {
        fs,
        os_user,
        name,
        worktree,
        session_dir,
        env,
        argv,
        remain_on_exit,
    } = start;
    let (fs, remain_on_exit) = (&**fs, *remain_on_exit);
    let account = resolve_pty_os_user(os_user).map_err(TmuxError::new)?;
    let keeps_its_pane = remain_on_exit.then(installed_tmux).transpose()?;
    let owner = (EffectiveIdentity::current().uid != account.uid).then_some(PaneEnvOwner {
        uid: account.uid,
        gid: account.gid,
    });
    let env_file =
        write_pane_env_file(fs, session_dir, owner, &pane_environment(fs, &account, env))?;
    let started = create_tddy_tmux_session(
        os_user,
        name,
        worktree,
        &agent_pane_command(&env_file, keeps_its_pane, argv),
        remain_on_exit,
    );
    if let Err(error) = started {
        remove_pane_env_file(fs, &env_file);
        return Err(error);
    }
    // A session whose clipboard cannot be enabled still runs its agent: copies from its programs
    // may not reach the viewer, which is logged, not fatal.
    if let Err(error) = enable_tmux_clipboard(os_user, name) {
        log::warn!(
            target: "tddy_daemon::tmux",
            "copies from programs in tmux session {name:?} of {os_user} may not reach the viewer: {error}"
        );
    }
    started_agent_pid(os_user, name, remain_on_exit)
}

/// What an agent's pane runs: `argv` itself, or — for a pane that is kept, given the tmux binary its
/// agent is recorded through — `argv` under the shell that waits for the terminal.
fn agent_pane_command(
    env_file: &Path,
    keeps_its_pane: Option<PathBuf>,
    argv: &[String],
) -> Vec<String> {
    match keeps_its_pane {
        Some(tmux) => kept_pane_command(env_file, &tmux, argv),
        None => pane_command(env_file, argv),
    }
}

/// The pid of the agent just started in tmux session `name`. A kept pane's agent is known once the
/// pane has recorded it, right before it runs; a pane that ends without having done so, or does
/// not within [`KEPT_AGENT_START_LIMIT`], is a failed start, and its tmux session is ended.
fn started_agent_pid(os_user: &str, name: &str, kept: bool) -> Result<u32, TmuxError> {
    if !kept {
        return pane_pid(os_user, name);
    }
    recorded_agent_pid(os_user, name).inspect_err(|_| {
        if let Err(error) = kill_tmux_session(os_user, name) {
            log::warn!(
                target: "tddy_daemon::tmux",
                "could not end tmux session {name:?} of {os_user} after a start that failed: {error}"
            );
        }
    })
}

/// Waits for the kept pane of tmux session `name` to record its agent.
fn recorded_agent_pid(os_user: &str, name: &str) -> Result<u32, TmuxError> {
    let deadline = Instant::now() + KEPT_AGENT_START_LIMIT;
    loop {
        // Read together: a pane that is dead here and names no agent never ran one.
        let read = read_pane_format(
            os_user,
            name,
            &format!("#{{pane_dead}} #{{{AGENT_PID_OPTION}}}"),
        )?;
        let (dead, recorded) = read.split_once(' ').unwrap_or((read.as_str(), ""));
        if let Ok(pid) = recorded.parse::<u32>() {
            return Ok(pid);
        }
        if dead != "0" {
            return Err(TmuxError::new(format!(
                "the pane of tmux session {name:?} ended before it ran its agent"
            )));
        }
        if Instant::now() >= deadline {
            return Err(TmuxError::new(format!(
                "the pane of tmux session {name:?} did not run its agent within {}s",
                KEPT_AGENT_START_LIMIT.as_secs()
            )));
        }
        std::thread::sleep(KEPT_AGENT_START_POLL);
    }
}

/// An agent to start in tmux session `name` as `os_user`, in `worktree`; `session_dir` holds its
/// pane environment file when this host writes it.
pub struct AgentTmuxStart<'a> {
    /// The filesystem the pane's environment file is written through.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub os_user: &'a str,
    pub name: &'a str,
    pub worktree: &'a Path,
    pub session_dir: &'a Path,
    pub env: &'a [(String, String)],
    pub argv: &'a [String],
    pub remain_on_exit: bool,
}

impl AgentTmuxStart<'_> {
    /// Start it, returning the pane's pid. With `users_shell` — the session user's on a supervised
    /// host — the user writes the pane's environment ([`start_agent_tmux_session_via_shell`]): this
    /// daemon may not hand a file of its own to them. Without one, this host writes it
    /// ([`start_agent_tmux_session`], on the blocking pool). The tmux calls are brokered as the user
    /// either way.
    pub async fn start(
        self,
        users_shell: Option<&dyn tddy_remote_shell_api::api::RemoteShell>,
    ) -> Result<u32, TmuxError> {
        if let Some(shell) = users_shell {
            return start_agent_tmux_session_via_shell(shell, &self).await;
        }
        let (os_user, name, worktree, session_dir) = (
            self.os_user.to_string(),
            self.name.to_string(),
            self.worktree.to_path_buf(),
            self.session_dir.to_path_buf(),
        );
        let fs = self.fs.clone();
        let (env, argv, remain_on_exit) =
            (self.env.to_vec(), self.argv.to_vec(), self.remain_on_exit);
        tokio::task::spawn_blocking(move || {
            start_agent_tmux_session(&AgentTmuxStart {
                fs,
                os_user: &os_user,
                name: &name,
                worktree: &worktree,
                session_dir: &session_dir,
                env: &env,
                argv: &argv,
                remain_on_exit,
            })
        })
        .await
        .map_err(|error| TmuxError::new(format!("the tmux start did not finish: {error}")))?
    }
}

/// [`start_agent_tmux_session`], but the pane environment file is written through `shell` — which
/// runs as `os_user` — instead of through `libc::chown`: for a supervised launch where the
/// daemon is an unprivileged service user that may not change ownership. Secrets travel over the
/// shell's stdin, never on an argv. A start that fails removes the file through the shell itself.
pub async fn start_agent_tmux_session_via_shell(
    shell: &dyn tddy_remote_shell_api::api::RemoteShell,
    start: &AgentTmuxStart<'_>,
) -> Result<u32, TmuxError> {
    let AgentTmuxStart {
        fs,
        os_user,
        name,
        worktree,
        env,
        argv,
        remain_on_exit,
        ..
    } = start;
    let (fs, remain_on_exit) = (&**fs, *remain_on_exit);
    let account = resolve_pty_os_user(os_user).map_err(TmuxError::new)?;
    let keeps_its_pane = remain_on_exit.then(installed_tmux).transpose()?;
    let env_file =
        write_pane_env_file_via_shell(shell, name, &pane_environment(fs, &account, env)).await?;
    let started = create_tddy_tmux_session(
        os_user,
        name,
        worktree,
        &agent_pane_command(&env_file, keeps_its_pane, argv),
        remain_on_exit,
    );
    if let Err(error) = started {
        remove_env_file_through_shell(shell, &env_file).await;
        return Err(error);
    }
    // A session whose clipboard cannot be enabled still runs its agent: copies from its programs
    // may not reach the viewer, which is logged, not fatal.
    if let Err(error) = enable_tmux_clipboard(os_user, name) {
        log::warn!(
            target: "tddy_daemon::tmux",
            "copies from programs in tmux session {name:?} of {os_user} may not reach the viewer: {error}"
        );
    }
    started_agent_pid(os_user, name, remain_on_exit)
}

/// Remove a pane environment file written through `shell`, best-effort: the start's own error is
/// the one the caller reports.
async fn remove_env_file_through_shell(
    shell: &dyn tddy_remote_shell_api::api::RemoteShell,
    env_file: &Path,
) {
    let quoted = format!("'{}'", env_file.to_string_lossy().replace('\'', r"'\''"));
    let _ = shell
        .exec(tddy_remote_shell_api::api::ExecRequest::new(format!(
            "rm -f -- {quoted}"
        )))
        .await;
}

/// Let programs in `os_user`'s tmux session `name` copy to the viewer's clipboard:
/// `allow-passthrough` on the session's own window (for tmux-aware programs, which wrap their
/// OSC 52 write in a DCS passthrough), and the server's `set-clipboard` upgraded from the default
/// `external` to `on` (for plain writes). An explicit `off` is left alone.
///
/// Both are attempted even when the first fails — an old tmux without `allow-passthrough` still
/// forwards plain writes once `set-clipboard` is on — and the first failure is the error.
pub fn enable_tmux_clipboard(os_user: &str, name: &str) -> Result<(), TmuxError> {
    let passthrough = run_tmux_as_user(os_user, &allow_passthrough_args(name)).and_then(|output| {
        if output.status.success() {
            Ok(())
        } else {
            Err(TmuxError::new(format!(
                "tmux could not pass programs' clipboard writes through session {name:?}: {}",
                stderr_of(&output)
            )))
        }
    });
    let clipboard = upgrade_set_clipboard(os_user, name);
    passthrough.and(clipboard)
}

/// Upgrade the server's `set-clipboard` from the default `external` to `on`, so plain OSC 52
/// writes from panes reach clients. Anything else the server holds — `on`, an explicit `off`, or
/// an unreadable value — is left alone ([`set_clipboard_needs_enabling`]).
fn upgrade_set_clipboard(os_user: &str, name: &str) -> Result<(), TmuxError> {
    let output = run_tmux_as_user(os_user, &show_set_clipboard_args())?;
    if !output.status.success() {
        return Err(TmuxError::new(format!(
            "tmux could not read the server clipboard for session {name:?}: {}",
            stderr_of(&output)
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !set_clipboard_needs_enabling(parse_set_clipboard(&stdout)) {
        return Ok(());
    }
    let output = run_tmux_as_user(os_user, &set_clipboard_on_args())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(TmuxError::new(format!(
            "tmux could not forward programs' clipboard writes for session {name:?}: {}",
            stderr_of(&output)
        )))
    }
}

/// Kill the tmux session `name` of `os_user`, and with it the agent running in it. Killing a
/// session that is not there is not an error.
pub fn kill_tmux_session(os_user: &str, name: &str) -> Result<(), TmuxError> {
    let args = vec![
        "kill-session".to_string(),
        "-t".to_string(),
        exact_target(name),
    ];
    let output = run_tmux_as_user(os_user, &args)?;
    if output.status.success() || reports_no_session(&stderr_of(&output)) {
        return Ok(());
    }
    Err(TmuxError::new(format!(
        "tmux could not kill session {name:?}: {}",
        stderr_of(&output)
    )))
}

/// Whether `os_user`'s tmux has a session `name`. A run that is refused (not as that user, or
/// tmux not installed) answers `false`, and the reason is logged rather than dropped. A caller that
/// must not read "could not ask" as "gone" — a check that a session survived its end — asks
/// [`tmux_session_lives`] instead.
pub fn tmux_session_alive(os_user: &str, name: &str) -> bool {
    match tmux_session_lives(os_user, name) {
        Ok(alive) => alive,
        Err(refusal) => {
            log::warn!(
                target: "tddy_daemon::tmux",
                "tmux session {name:?} of {os_user} is reported as not alive: {refusal}"
            );
            false
        }
    }
}

/// Whether `os_user`'s tmux has a session `name`, or why that cannot be told: tmux could not be run
/// as that user. A tmux with no server running has no session, which is an answer.
pub fn tmux_session_lives(os_user: &str, name: &str) -> Result<bool, TmuxError> {
    let args = vec![
        "has-session".to_string(),
        "-t".to_string(),
        exact_target(name),
    ];
    run_tmux_as_user(os_user, &args).map(|output| output.status.success())
}

/// The pid of the agent in the first pane of `os_user`'s tmux session `name`: the one a kept pane
/// recorded ([`AGENT_PID_OPTION`]), else the pane's own process, which is then the agent.
pub fn pane_pid(os_user: &str, name: &str) -> Result<u32, TmuxError> {
    let printed = read_pane_format(
        os_user,
        name,
        &format!("#{{?{AGENT_PID_OPTION},#{{{AGENT_PID_OPTION}}},#{{pane_pid}}}}"),
    )?;
    printed.parse::<u32>().map_err(|_| {
        TmuxError::new(format!(
            "tmux reported no pane pid for session {name:?}: {printed:?}"
        ))
    })
}

/// `format` of the pane of `os_user`'s tmux session `name`, as tmux prints it, trimmed.
fn read_pane_format(os_user: &str, name: &str, format: &str) -> Result<String, TmuxError> {
    // `=<name>:` names the session's current window. A bare `=<name>` prints nothing for a pane
    // format on tmux 3.6, so the window is named explicitly.
    let args = vec![
        "display-message".to_string(),
        "-p".to_string(),
        "-t".to_string(),
        format!("{}:", exact_target(name)),
        format.to_string(),
    ];
    let output = run_tmux_as_user(os_user, &args)?;
    if !output.status.success() {
        return Err(TmuxError::new(format!(
            "tmux could not read the pane of session {name:?}: {}",
            stderr_of(&output)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// The pid of the agent in the first pane of `os_user`'s tmux session `name` ([`pane_pid`]), and
/// when that process started ([`crate::process_start::process_start`]) — read together, so a
/// signal sent to the pid later can first check it still names the same process.
pub fn pane_pid_and_start(os_user: &str, name: &str) -> Result<(u32, ProcessStart), TmuxError> {
    let pid = pane_pid(os_user, name)?;
    let start = crate::process_start::process_start(pid).ok_or_else(|| {
        TmuxError::new(format!(
            "the pane process {pid} of session {name:?} has no start time: it is gone"
        ))
    })?;
    Ok((pid, start))
}

/// Kill tmux session `name` of `os_user` on the blocking pool. The caller is already failing or
/// closing, so a kill that fails is logged — saying it was `why` (`"a start that failed"`, `"a tab
/// that closed"`) — rather than returned; a session that is not there is not a failure.
///
/// The one copy of what `claude_cli_tmux::stop_tmux_session_of_failed_start` and
/// `recorded_tabs::kill_tmux_session_blocking` each did (`#tab-hardening` 2/4).
pub async fn kill_tmux_session_logged(os_user: &str, name: &str, why: &str) {
    let (user, session) = (os_user.to_string(), name.to_string());
    match tokio::task::spawn_blocking(move || kill_tmux_session(&user, &session)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            log::warn!(
                target: "tddy_daemon::tmux",
                "could not stop tmux session {name:?} of {os_user} ({why}): {error}"
            )
        }
        Err(error) => {
            log::warn!(
                target: "tddy_daemon::tmux",
                "the stop of tmux session {name:?} of {os_user} ({why}) did not finish: {error}"
            )
        }
    }
}
