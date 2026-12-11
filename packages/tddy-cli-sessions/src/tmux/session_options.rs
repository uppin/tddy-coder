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
    let _ = name;
    // TODO(tmux-mouse): implement
    todo!("TODO(tmux-mouse): mouse_on_args")
}

/// The arguments of `tmux set-option` that give session `name` a `history-limit` of `lines`:
/// `set-option -t =<name>: history-limit <lines>`.
pub fn history_limit_args(name: &str, lines: u32) -> Vec<String> {
    let _ = (name, lines);
    // TODO(tmux-mouse): implement
    todo!("TODO(tmux-mouse): history_limit_args")
}

/// The tmux command lines that create session `name` with tddy's options, in order: the session on
/// the placeholder [`TDDY_BOOT_WINDOW`], [`history_limit_args`] and [`mouse_on_args`], a window in
/// `worktree` running `command` (`new-window -t =<name>: -c <worktree> -- command…`), and the
/// placeholder killed. Each element is one tmux invocation's arguments.
pub fn tddy_session_creation_steps(
    name: &str,
    worktree: &Path,
    command: &[String],
) -> Vec<Vec<String>> {
    let _ = (name, worktree, command);
    // TODO(tmux-mouse): implement
    todo!("TODO(tmux-mouse): tddy_session_creation_steps")
}

/// Create `os_user`'s tmux session `name` running `command` in `worktree`, carrying tddy's options
/// ([`tddy_session_creation_steps`]). An empty `command` runs tmux's default command (the user's
/// shell), as `new-session` without one does. A step that fails ends the half-made session and is the
/// error.
pub fn create_tddy_tmux_session(
    os_user: &str,
    name: &str,
    worktree: &Path,
    command: &[String],
) -> Result<(), TmuxError> {
    let _ = (os_user, name, worktree, command);
    // TODO(tmux-mouse): implement
    todo!("TODO(tmux-mouse): create_tddy_tmux_session")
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
    let _ = (os_user, name, worktree);
    // TODO(tmux-mouse): implement
    todo!("TODO(tmux-mouse): ensure_tmux_new_tab_session")
}
