//! The agent pane of a tmux-run session after its process exits (`#tmux-agent` 3/3): kept with
//! `remain-on-exit`, probed for being dead, and read back whole for an exit hook.
//!
//! tmux closes a pane on its process's exit without reading what is left in the terminal, so the last
//! lines of an agent that exits right after printing them can be lost for good. A kept pane therefore
//! runs its agent under a shell ([`KEPT_PANE_SCRIPT`]) that ends only once the terminal has answered a
//! query: tmux answers in order, so it has read everything before it. The pane's process is then that
//! shell, and the agent's own pid is on the pane as [`AGENT_PID_OPTION`].

use std::path::Path;

use super::pane_env::PANE_SHELL;
use super::{exact_target, reports_no_session, run_tmux_as_user, stderr_of, TmuxError};

/// The tmux pane option holding the pid of a kept pane's agent. A pane without it runs its agent as
/// its own process.
pub const AGENT_PID_OPTION: &str = "@tddy_agent_pid";

/// What a kept pane runs, as `sh -c KEPT_PANE_SCRIPT sh <env file> <tmux> <argv…>`: source the
/// environment file and delete it, run the agent's argv, and once it has exited wait for the
/// terminal to answer a cursor-position query (`ESC [ 6 n`, answered `ESC [ <row> ; <column> R`).
/// Its exit status is the agent's.
///
/// The agent is `exec`ed by a shell that first records its own pid as [`AGENT_PID_OPTION`]; an agent
/// that cannot be recorded is not run. The outer shell catches `SIGINT` and `SIGQUIT`, which a Ctrl-C
/// sends to it as well as to the agent, so it outlives them; the agent gets their defaults. Keys typed
/// before the answer are read past.
pub const KEPT_PANE_SCRIPT: &str = r#". "$1"; rm -f -- "$1"; tmux=$2; shift 2
trap : INT QUIT
/bin/sh -c '"$0" set-option -p -t "$TMUX_PANE" @tddy_agent_pid "$$" && exec "$@"' "$tmux" "$@"
code=$?
if stty -icanon -echo min 1 time 0; then
  esc=$(printf '\033'); answer=
  printf '\033[6n'
  while byte=$(dd bs=1 count=1 2>/dev/null; printf x); byte=${byte%x}; [ -n "$byte" ]; do
    answer=$answer$byte
    case $answer in *"$esc["[0-9]*";"[0-9]*R) break ;; esac
  done
fi
exit "$code""#;

/// A kept pane's command: [`KEPT_PANE_SCRIPT`] sourcing `env_file`, recording the agent through the
/// tmux binary `tmux`, then running `argv`.
pub fn kept_pane_command(env_file: &Path, tmux: &Path, argv: &[String]) -> Vec<String> {
    let mut command = vec![
        PANE_SHELL.to_string(),
        "-c".to_string(),
        KEPT_PANE_SCRIPT.to_string(),
        "sh".to_string(),
        env_file.to_string_lossy().into_owned(),
        tmux.to_string_lossy().into_owned(),
    ];
    command.extend(argv.iter().cloned());
    command
}

/// The arguments of `tmux set-option` that keep session `name`'s pane after its process exits:
/// `set-option -t =<name>: remain-on-exit on`. `remain-on-exit` is a window option, so the target is
/// the session's current window (`:`), which a bare `=<name>` does not name on tmux 3.6 ("no such
/// window"). `=` stops tmux matching a prefix.
pub fn remain_on_exit_args(name: &str) -> Vec<String> {
    vec![
        "set-option".to_string(),
        "-t".to_string(),
        format!("{}:", exact_target(name)),
        "remain-on-exit".to_string(),
        "on".to_string(),
    ]
}

/// The arguments of `tmux capture-pane` that print session `name`'s pane with its whole scrollback:
/// `capture-pane -p -S - -t =<name>:`. The window is named, as [`super::pane_pid`] does: a bare session
/// target does not name a pane on tmux 3.6 ("can't find pane").
pub fn capture_pane_args(name: &str) -> Vec<String> {
    vec![
        "capture-pane".to_string(),
        "-p".to_string(),
        "-S".to_string(),
        "-".to_string(),
        "-t".to_string(),
        format!("{}:", exact_target(name)),
    ]
}

/// The final screen of the dead pane of `os_user`'s tmux session `name` — everything the agent
/// printed, scrollback included. The exit-hook source of a tmux-run main.
pub fn capture_final_screen(os_user: &str, name: &str) -> Result<String, TmuxError> {
    let output = run_tmux_as_user(os_user, &capture_pane_args(name))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(TmuxError::new(format!(
            "tmux could not capture the pane of session {name:?}: {}",
            stderr_of(&output)
        )))
    }
}

/// Where a session's agent pane is, as the watcher of a tmux-run agent reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneState {
    /// The agent's process is running.
    Running,
    /// The agent's process has exited and its pane is kept (`remain-on-exit`) with its final screen.
    Exited,
    /// The tmux session is gone, so there is no pane at all.
    SessionGone,
}

/// The state of the pane of `os_user`'s tmux session `name`. `#{pane_dead}` is `1` once the pane's
/// process has exited under `remain-on-exit` — for a kept pane, once its final screen is complete.
pub fn pane_state(os_user: &str, name: &str) -> Result<PaneState, TmuxError> {
    // The window is named explicitly, as [`super::pane_pid`] does: a bare session target prints nothing
    // for a pane format.
    let args = vec![
        "display-message".to_string(),
        "-p".to_string(),
        "-t".to_string(),
        format!("{}:", exact_target(name)),
        "#{pane_dead}".to_string(),
    ];
    let output = run_tmux_as_user(os_user, &args)?;
    if !output.status.success() {
        let stderr = stderr_of(&output);
        return if reports_no_session(&stderr) {
            Ok(PaneState::SessionGone)
        } else {
            Err(TmuxError::new(format!(
                "tmux could not read the pane state of session {name:?}: {stderr}"
            )))
        };
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    match stdout.trim() {
        // tmux 3.6 answers an absent session's pane with success and no output, not an error.
        "" => Ok(PaneState::SessionGone),
        "0" => Ok(PaneState::Running),
        "1" => Ok(PaneState::Exited),
        other => Err(TmuxError::new(format!(
            "tmux reported no pane state for session {name:?}: {other:?}"
        ))),
    }
}
