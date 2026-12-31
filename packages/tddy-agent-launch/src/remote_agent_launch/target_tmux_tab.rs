//! A target session's **tmux tabs on the target** (`#target-tmux` 2/2): the target login's tmux
//! sessions listed through its login shell, and a tab that is a client of a tmux session there — a
//! tmux session a person keeps, one the tab names anew, or one the tab's agent runs in.
//!
//! Every tab runs one command through the target's login shell, in the session's worktree there: a
//! tmux session by the tab's name is made with tddy's options when none lives
//! ([`target_tddy_tmux_session_fragment`]), then the tab attaches to it. A session the tab did not
//! make — a person's own — is left exactly as it is.
//!
//! The client announces the clipboard feature, as a host tab's
//! does, so the target's tmux forwards clipboard writes to it.
//!
//! An agent's own session ([`target_agent_tmux_tab_command`]) additionally enables that forwarding
//! before it attaches — tmux's defaults swallow a program's OSC 52 — while a person's own session
//! keeps the target login's tmux configuration untouched.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-23-target-tmux.md (n2)

use std::path::Path;
use std::sync::Arc;

use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_cli_sessions::tmux::{
    parse_list_sessions, LIST_SESSIONS_FORMAT, TDDY_BOOT_WINDOW, TDDY_TMUX_HISTORY_LIMIT,
    UTF8_CLIENT_FLAG,
};
use tddy_core::ssh_exec::shell_single_quote;
use tddy_remote_shell::{ExecRequest, RemoteShell, RemoteShellError};
use tddy_terminal_rpc_api::api::TmuxSession;

use super::agent_probe::probe_tmux_on_target;
use super::target_login_run;
use super::target_tab::{reach_the_worktree, spawn_tab_client};
use super::{RemoteLaunchError, TargetTab};

/// The kind a tmux tab on a target is listed under.
const TMUX_TAB_KIND: &str = "tmux";

/// What tmux says when no server runs for the login: an empty listing, not a failure.
fn no_tmux_server(stderr: &str) -> bool {
    let lowered = stderr.to_lowercase();
    lowered.contains("no server running") || lowered.contains("error connecting")
}

/// `inner` run by the target's login shell in `worktree`.
fn in_the_worktree(worktree: &Path, inner: &str) -> String {
    format!(
        "cd {} && {}",
        shell_single_quote(&worktree.to_string_lossy()),
        target_login_run(inner)
    )
}

/// The tmux sessions of the target login `shell` reaches, listed through its login shell from
/// `worktree`: empty when no tmux server runs there, [`RemoteLaunchError::TmuxNotOnTarget`] when its
/// login shell finds no `tmux`.
pub async fn list_target_tmux_sessions(
    shell: &dyn RemoteShell,
    worktree: &Path,
) -> Result<Vec<TmuxSession>, RemoteLaunchError> {
    probe_tmux_on_target(shell, worktree).await?;
    let listing = in_the_worktree(
        worktree,
        &format!(
            "exec tmux {UTF8_CLIENT_FLAG} list-sessions -F {}",
            shell_single_quote(LIST_SESSIONS_FORMAT)
        ),
    );
    let output = shell
        .exec(ExecRequest::new(listing))
        .await
        .map_err(RemoteLaunchError::Shell)?;
    if output.status == 0 {
        return Ok(parse_list_sessions(&String::from_utf8_lossy(
            &output.stdout,
        )));
    }
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if no_tmux_server(&stderr) {
        return Ok(Vec::new());
    }
    Err(RemoteLaunchError::Shell(RemoteShellError::Exited {
        status: output.status,
        stderr,
    }))
}

/// The command a tmux tab runs on a target: the session `name` made with tddy's options when none
/// lives ([`target_tddy_tmux_session_fragment`]), then the tab attached to it — in `worktree`,
/// through the target's login shell, running `inner` (a shell command, quoted here as one word) in the new
/// session's window when it is made, or the login's shell when `inner` is `None`. The client
/// announces the clipboard feature (`-T clipboard`), as a host tab's does.
pub fn target_tmux_tab_command(worktree: &Path, name: &str, inner: Option<&str>) -> String {
    let tmux = format!(
        "{}; exec tmux -T clipboard attach-session -t {}",
        target_tddy_tmux_session_fragment(name, inner),
        shell_single_quote(&format!("={name}")),
    );
    in_the_worktree(worktree, &tmux)
}

/// The shell fragment that enables clipboard forwarding on the target's tmux session `name` (an
/// agent's own): `allow-passthrough` on the session's window, so tmux-aware programs' wrapped
/// OSC 52 writes pass through, and the server's `set-clipboard` upgraded from the default
/// `external` to `on`, so plain writes are forwarded. An explicit `off` is the target login's
/// hardening and is left alone — the same rule [`tddy_cli_sessions::tmux`] applies on the host
/// ([`set_clipboard_needs_enabling`](tddy_cli_sessions::tmux::set_clipboard_needs_enabling)), in
/// the target's shell because no tddy binary runs there. The steps never abort the chain (`;`, and
/// each silenced): an old tmux without `allow-passthrough` still forwards plain writes, and a
/// session already gone fails the caller instead.
fn target_tmux_clipboard_fragment(name: &str) -> String {
    let window = shell_single_quote(&format!("={name}:"));
    format!(
        "tmux set-option -t {window} allow-passthrough on 2>/dev/null; \
         if [ \"$(tmux show-options -s set-clipboard 2>/dev/null)\" = \"set-clipboard external\" ]; \
         then tmux set-option -s set-clipboard on 2>/dev/null; fi"
    )
}

/// The shell fragment that makes the target's tmux session `name` with tddy's options when no session
/// by that name lives (`#term-buffer` 2/3), and leaves a living one exactly as it is: the session is
/// created on a placeholder window, given `history-limit` 10000 and `mouse on`, then given the window
/// that runs `inner` (quoted here as one shell word; the login's shell when `None`), and the
/// placeholder is killed — the same sequence [`tddy_cli_sessions::tmux::tddy_session_creation_steps`]
/// runs on the host, in the target's shell because no tddy binary runs there. tmux applies
/// `history-limit` only to panes created after it is set, which is why the placeholder exists.
pub(crate) fn target_tddy_tmux_session_fragment(name: &str, inner: Option<&str>) -> String {
    let target = shell_single_quote(&format!("={name}"));
    let window = shell_single_quote(&format!("={name}:"));
    let boot = shell_single_quote(&format!("={name}:{TDDY_BOOT_WINDOW}"));
    let window_command = match inner {
        Some(inner) => format!("tmux new-window -t {window} {}", shell_single_quote(inner)),
        None => format!("tmux new-window -t {window}"),
    };
    format!(
        "tmux has-session -t {target} 2>/dev/null || {{ \
         tmux new-session -d -s {} -n {TDDY_BOOT_WINDOW}; \
         tmux set-option -t {window} history-limit {TDDY_TMUX_HISTORY_LIMIT}; \
         tmux set-option -t {window} mouse on; \
         {window_command}; \
         tmux kill-window -t {boot}; }}",
        shell_single_quote(name),
    )
}

/// How many times the attach commands' [`wait_for_dropped_clients_fragment`] asks the target's tmux
/// for the session's clients before it attaches anyway (`#term-buffer` 5/5): 100 polls of
/// [`DROPPED_CLIENT_POLL_SECONDS`], 10 s.
pub(crate) const DROPPED_CLIENT_WAIT_POLLS: u32 = 100;

/// The pause between two polls of [`wait_for_dropped_clients_fragment`], as the target's `sleep`
/// takes it.
pub(crate) const DROPPED_CLIENT_POLL_SECONDS: &str = "0.1";

/// The shell fragment that waits, on the target, until tddy's tmux session `name` has no client
/// attached (`#term-buffer` 5/5): `tmux list-clients -t =<name>` every
/// [`DROPPED_CLIENT_POLL_SECONDS`] while it lists one, for at most `polls` pauses — the attach
/// commands pass [`DROPPED_CLIENT_WAIT_POLLS`]. On tmux 3.6a a client killed while another connects can end the tmux server and every
/// agent in it, so a new client never attaches while a dropped one is still being torn down. A
/// session that does not live, or a target with no tmux server, lists nothing and ends the wait at
/// once. A client still listed at the bound is attached to anyway (operator, 2026-12-12): the
/// fragment says so on stderr (`tddy: a client is still attached to tmux session <name>;
/// attaching anyway`), and the command goes on.
pub(crate) fn wait_for_dropped_clients_fragment(name: &str, polls: u32) -> String {
    let target = shell_single_quote(&format!("={name}"));
    format!(
        "n=0; while [ -n \"$(tmux list-clients -t {target} 2>/dev/null)\" ]; do \
         if [ \"$n\" -ge {polls} ]; then \
         echo 'tddy: a client is still attached to tmux session {name}; attaching anyway' >&2; \
         break; fi; n=$((n+1)); sleep {DROPPED_CLIENT_POLL_SECONDS}; done"
    )
}

/// Where a tmux session `tmux_session` on a target finds the operator's **forwarded** ssh agent,
/// as a word for the target's shell to expand: `"$HOME/.ssh/tddy-agent-<tmux session>.sock"`
/// (`#target-key` 1/3).
///
/// One link per tmux session. A forwarded socket belongs to one connection, and two forwarding
/// sessions on one target, from two operators' machines, must not repoint each other.
pub fn forwarded_agent_link(tmux_session: &str) -> String {
    format!("\"$HOME/.ssh/tddy-agent-{tmux_session}.sock\"")
}

/// `command` (a tmux command that creates or attaches to `tmux_session`), first pointing
/// [`forwarded_agent_link`] at the socket this connection forwards and exporting it as
/// `SSH_AUTH_SOCK`:
///
/// ```text
/// mkdir -p "$HOME/.ssh" && ln -sfn "$SSH_AUTH_SOCK" <link>; SSH_AUTH_SOCK=<link>; export SSH_AUTH_SOCK; <command>
/// ```
///
/// The pane takes the link through tmux's `update-environment` when the session is created, and
/// each later attach repoints the link at that connection's live socket. So a session whose first
/// connection dropped regains the agent on the next attach. Applied only to a shell that forwards
/// ([`tddy_remote_shell::RemoteShell::agent_forwarding`]).
pub fn with_forwarded_agent_link(tmux_session: &str, command: &str) -> String {
    let link = forwarded_agent_link(tmux_session);
    format!(
        "mkdir -p \"$HOME/.ssh\" && ln -sfn \"$SSH_AUTH_SOCK\" {link}; \
         SSH_AUTH_SOCK={link}; export SSH_AUTH_SOCK; {command}"
    )
}

/// The command an agent tab runs in tmux on a target: it first waits for the dropped client
/// ([`wait_for_dropped_clients_fragment`]), then the session `name` is made with tddy's options
/// running `inner` (a shell command, quoted here as one word) when none lives
/// ([`target_tddy_tmux_session_fragment`]), clipboard forwarding enabled on it, then the tab attached
/// to it — in `worktree`, through the target's login shell. A session already living is left as it
/// is by the fragment's guard, with forwarding enabled on it all the same. The client's
/// `-T clipboard` and the enablement are what carry a program's OSC 52 copy to the viewer.
pub fn target_agent_tmux_tab_command(worktree: &Path, name: &str, inner: &str) -> String {
    let tmux = format!(
        "{}; {}; {}; exec tmux -T clipboard attach-session -t {}",
        wait_for_dropped_clients_fragment(name, DROPPED_CLIENT_WAIT_POLLS),
        target_tddy_tmux_session_fragment(name, Some(inner)),
        target_tmux_clipboard_fragment(name),
        shell_single_quote(&format!("={name}")),
    );
    in_the_worktree(worktree, &tmux)
}

/// Enable clipboard forwarding on the target's tmux session `name` (an agent's own), through its
/// login shell: [`target_tmux_clipboard_fragment`]. The session must already live — the caller runs
/// this once the agent is known to have started. A target whose tmux refuses is the shell's error.
pub async fn enable_target_tmux_clipboard(
    shell: &dyn RemoteShell,
    name: &str,
) -> Result<(), RemoteLaunchError> {
    shell
        .exec(ExecRequest::new(target_login_run(
            &target_tmux_clipboard_fragment(name),
        )))
        .await
        .map_err(RemoteLaunchError::Shell)?
        .success_or_exited()
        .map_err(RemoteLaunchError::Shell)?;
    Ok(())
}

/// [`enable_target_tmux_clipboard`], for a caller whose agent already runs: a session that refuses
/// still runs its agent, so a failure is logged — copies from its programs may not reach the
/// viewer — rather than returned.
pub async fn enable_target_tmux_clipboard_logged(shell: &dyn RemoteShell, name: &str) {
    if let Err(error) = enable_target_tmux_clipboard(shell, name).await {
        log::warn!(
            "copies from programs in tmux session {name:?} on the target may not reach the viewer: {error}"
        );
    }
}

/// Open the tab `terminal_id` of `session_id` as a client of the tmux session `name` on the target
/// `tab.shell` reaches — attached when it lives, made in `tab.worktree` otherwise — and register the
/// local PTY that is its terminal with `manager`. The target is reached first and asked for tmux:
/// an unreachable target fails [`RemoteLaunchError::Shell`], a target without tmux
/// [`RemoteLaunchError::TmuxNotOnTarget`], before any terminal is registered.
pub async fn launch_tmux_tab_on_target(
    manager: &CliSessionManager,
    session_id: &str,
    terminal_id: &str,
    tab: TargetTab<'_>,
    name: &str,
) -> Result<Arc<PtyHandle>, RemoteLaunchError> {
    reach_the_worktree(&tab).await?;
    probe_tmux_on_target(tab.shell.as_ref(), tab.worktree).await?;
    let command = target_tmux_tab_command(tab.worktree, name, None);
    spawn_tab_client(
        manager,
        session_id,
        terminal_id,
        &tab,
        TMUX_TAB_KIND,
        &command,
        // A person's own tmux session: a client of nothing the session keeps, never watched.
        tddy_cli_sessions::cli_session_manager::TmuxRun::with_location(None, None, None),
    )
    .await
}

/// Kill the tmux session `name` on the target `shell` reaches, through its login shell. A tmux
/// session — or server — already gone is not an error.
pub async fn end_target_tmux_session_named(
    shell: &dyn RemoteShell,
    name: &str,
) -> Result<(), RemoteLaunchError> {
    let name = shell_single_quote(&format!("={name}"));
    // A session or server already gone is what the end wants; any other refusal is reported.
    let inner = format!(
        "out=$(tmux kill-session -t {name} 2>&1) && exit 0; \
         case \"$out\" in *\"can't find session\"*|*\"no server running\"*|*\"error connecting to\"*) exit 0;; esac; \
         printf '%s\\n' \"$out\" >&2; exit 1"
    );
    shell
        .exec(ExecRequest::new(target_login_run(&inner)))
        .await
        .map_err(RemoteLaunchError::Shell)?
        .success_or_exited()
        .map_err(RemoteLaunchError::Shell)?;
    Ok(())
}

/// The command a re-attach runs on a target: it first waits for the dropped client
/// ([`wait_for_dropped_clients_fragment`]), then `tmux attach-session` to exactly `name` in
/// `worktree`, through the target's login shell — attach only, never `new-session -A`, so a
/// re-attach never (re)creates a session or relaunches an agent (`#target-reconnect` 2/3, D2).
/// The client announces the clipboard feature (`-T clipboard`), as a host attach does.
pub fn target_tmux_attach_command(worktree: &Path, name: &str) -> String {
    let tmux = format!(
        "{}; exec tmux -T clipboard attach-session -t {}",
        wait_for_dropped_clients_fragment(name, DROPPED_CLIENT_WAIT_POLLS),
        shell_single_quote(&format!("={name}"))
    );
    in_the_worktree(worktree, &tmux)
}

/// What tmux itself says when the session it was asked for is not there: the probe's *gone*
/// answers. Anything else a probe exits with means the question could not be asked.
fn tmux_says_gone(stderr: &str) -> bool {
    let lowered = stderr.to_lowercase();
    lowered.contains("can't find session")
        || lowered.contains("no server running")
        || lowered.contains("error connecting")
}

/// Whether the target `shell` reaches holds the tmux session `name` — tri-state
/// (`#target-reconnect` 2/3): exit 0 lives; exit 1 with tmux's own gone words
/// ([`tmux_says_gone`]) is gone; anything else — an `exec` failure, ssh's 255, a login shell
/// without tmux (127), exit 1 with other words — is `Err`, could-not-tell, never gone.
pub async fn target_tmux_session_lives(
    shell: &dyn RemoteShell,
    name: &str,
) -> Result<bool, RemoteLaunchError> {
    let inner = format!(
        "exec tmux has-session -t {}",
        shell_single_quote(&format!("={name}"))
    );
    let output = shell
        .exec(ExecRequest::new(target_login_run(&inner)))
        .await
        .map_err(RemoteLaunchError::Shell)?;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    match output.status {
        0 => Ok(true),
        1 if tmux_says_gone(&stderr) => Ok(false),
        status => Err(RemoteLaunchError::Shell(RemoteShellError::Exited {
            status,
            stderr,
        })),
    }
}

#[cfg(test)]
mod tests;
