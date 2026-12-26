//! The tmux options every session **tddy creates** carries, so the wheel works inside tmux as it does
//! without it (`#term-buffer` 2/3):
//!
//! - **`mouse on`** (a session option). tmux then turns mouse tracking on at its client, the browser
//!   reports the wheel to tmux, and tmux hands it to a pane program that tracks the mouse (Claude's
//!   fullscreen renderer) or scrolls its own history in copy-mode for one that does not (a shell).
//!   With the default `mouse off` the browser sees tmux's alternate screen without tracking and turns
//!   the wheel into arrow keys, which Claude reads as prompt history.
//! - **`history-limit`** of [`TDDY_TMUX_HISTORY_LIMIT`] lines — what copy-mode scrolls through. tmux
//!   applies it only to panes created **after** it is set (verified on 3.6a), so the session is
//!   created on a placeholder window, given the option, and only then given the window that runs the
//!   command; the placeholder is killed.
//!
//! A session tddy did not create — a tab attached to the user's own tmux session — is never changed,
//! and no server-global option is touched.

use std::path::Path;

use super::TmuxError;

/// Lines of tmux history (copy-mode scrollback) a session tddy creates keeps.
pub const TDDY_TMUX_HISTORY_LIMIT: u32 = 10_000;

/// The name of the placeholder window a tddy-created session is born with, killed once the session's
/// own window exists.
pub const TDDY_BOOT_WINDOW: &str = "tddy-boot";

/// The arguments of `tmux set-option` that turn the mouse on for session `name`:
/// `set-option -t =<name>: mouse on`. `mouse` is a session option; tmux 3.6a refuses a bare `=<name>`
/// target for `set-option`, and accepts `=<name>:`.
pub fn mouse_on_args(name: &str) -> Vec<String> {
    set_session_option_args(name, "mouse", "on")
}

/// The arguments of `tmux set-option` that give session `name` a `history-limit` of `lines`:
/// `set-option -t =<name>: history-limit <lines>`.
pub fn history_limit_args(name: &str, lines: u32) -> Vec<String> {
    set_session_option_args(name, "history-limit", &lines.to_string())
}

/// The arguments of `tmux set-option` that set the session option `option` of session `name` to
/// `value`: `set-option -t =<name>: option value`.
fn set_session_option_args(name: &str, option: &str, value: &str) -> Vec<String> {
    vec![
        "set-option".to_string(),
        "-t".to_string(),
        format!("{}:", super::exact_target(name)),
        option.to_string(),
        value.to_string(),
    ]
}

/// The tmux command lines that create session `name` with tddy's options, in order: the session on
/// the placeholder [`TDDY_BOOT_WINDOW`], [`history_limit_args`] and [`mouse_on_args`], a window in
/// `worktree` running `command` (`new-window -t =<name>: -c <worktree> -- command…`), and the
/// placeholder killed. Each element is one tmux invocation's arguments. An empty `command` runs
/// tmux's default command (the user's shell), as `new-window` without one does.
///
/// `remain_on_exit` keeps the window's pane after `command` exits
/// ([`super::pane::remain_on_exit_args`]), set in the **same** tmux invocation as `new-window`
/// (`new-window … ; set-option …`): the server runs both before it handles the command's exit, so
/// a command that exits at once still leaves its pane. Set by a later invocation, it raced that
/// exit — the window, then the session, then the server were gone before it ran.
pub fn tddy_session_creation_steps(
    name: &str,
    worktree: &Path,
    command: &[String],
    remain_on_exit: bool,
) -> Vec<Vec<String>> {
    let mut window = vec![
        "new-window".to_string(),
        "-t".to_string(),
        format!("{}:", super::exact_target(name)),
        "-c".to_string(),
        worktree.to_string_lossy().into_owned(),
    ];
    if !command.is_empty() {
        window.push("--".to_string());
        window.extend(command.iter().cloned());
    }
    if remain_on_exit {
        window.push(";".to_string());
        window.extend(super::pane::remain_on_exit_args(name));
    }
    vec![
        vec![
            "new-session".to_string(),
            "-d".to_string(),
            "-s".to_string(),
            name.to_string(),
            "-n".to_string(),
            TDDY_BOOT_WINDOW.to_string(),
        ],
        history_limit_args(name, TDDY_TMUX_HISTORY_LIMIT),
        mouse_on_args(name),
        window,
        vec![
            "kill-window".to_string(),
            "-t".to_string(),
            format!("{}:{TDDY_BOOT_WINDOW}", super::exact_target(name)),
        ],
    ]
}

/// Create `os_user`'s tmux session `name` running `command` in `worktree`, carrying tddy's options
/// ([`tddy_session_creation_steps`]). An empty `command` runs tmux's default command (the user's
/// shell), as `new-session` without one does. A step that fails ends the half-made session and is the
/// error.
///
/// A failure of the first step — the session's creation — ends nothing: a session by that name then
/// either is not there or was made by someone else in the meantime, and neither is tddy's to kill.
pub fn create_tddy_tmux_session(
    os_user: &str,
    name: &str,
    worktree: &Path,
    command: &[String],
    remain_on_exit: bool,
) -> Result<(), TmuxError> {
    let steps = tddy_session_creation_steps(name, worktree, command, remain_on_exit);
    for (index, args) in steps.iter().enumerate() {
        let failure = super::run_tmux_as_user(os_user, args).and_then(|output| {
            if output.status.success() {
                Ok(())
            } else {
                Err(TmuxError::new(format!(
                    "tmux refused {:?}: {}",
                    args,
                    super::stderr_of(&output)
                )))
            }
        });
        if let Err(error) = failure {
            // The session is ours only once its creation has succeeded.
            if index > 0 {
                let _ = crate::tmux::session::kill_tmux_session(os_user, name);
            }
            return Err(TmuxError::new(format!(
                "tmux could not make session {name:?} with tddy's options: {error}"
            )));
        }
    }
    Ok(())
}

/// Make sure `os_user` has a tmux session `name` for a **tmux-new tab** to attach to: when tmux holds
/// none by that name, create it in `worktree` running the user's shell with tddy's options
/// ([`create_tddy_tmux_session`]) and return `true`; when one exists — the user's own, or one made
/// earlier — leave it exactly as it is and return `false`. The tab then attaches its client with
/// [`super::tmux_attach_argv`] instead of `new-session -A`, whose create-or-attach could not tell the
/// two cases apart.
pub fn ensure_tmux_new_tab_session(
    os_user: &str,
    name: &str,
    worktree: &Path,
) -> Result<bool, TmuxError> {
    if crate::tmux::session::tmux_session_lives(os_user, name)? {
        return Ok(false);
    }
    create_tddy_tmux_session(os_user, name, worktree, &[], false)?;
    Ok(true)
}
