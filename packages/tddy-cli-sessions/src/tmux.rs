//! The host's tmux: the sessions a "tmux" tab can attach to, the client a tab runs, and the tmux
//! sessions a Claude CLI agent runs *in* (`#tmux-agent` 1/3).
//!
//! Everything runs **as the session's OS user**, so it reaches that user's own tmux server — the
//! sessions they started in their own terminals. A client announces that it accepts OSC 52 with
//! `-T clipboard`, a per-client feature, so tmux copy-mode copies reach the browser. An agent
//! session additionally gets `allow-passthrough` on its own window, and the server's
//! `set-clipboard` is upgraded from the default `external` to `on` — tmux offers no
//! session-scoped knob for plain writes (a session target is accepted but sets it globally), so
//! the upgrade is server-wide at runtime; an explicit `off` is the user's hardening and is left
//! alone. The user's `~/.tmux.conf` is never touched.
//!
//! The binary is `TDDY_TMUX_BINARY` when set and non-empty, else `tmux` on the daemon's `PATH`.
//!
//! Moved here from `tddy-session-lifecycle`'s `tmux_host.rs`, so `tddy-agent-launch` — which
//! `tddy-session-lifecycle` depends on — can use it too.

use std::path::{Path, PathBuf};

use tddy_daemon_kernel_privilege::{
    plan_privilege_change_from, pty_user_env_overrides, resolve_target_account, EffectiveIdentity,
    ResolvedPtyUser,
};
use tddy_spawn_api::api::user_processes::{UserProcesses, UserRunRefused};

/// What runs tmux as an OS user, installed once by the session host when it is built (the spawn
/// backend behind it is process-global, decided at startup). With none installed a tmux run is an
/// error.
static USER_RUNNER: std::sync::OnceLock<std::sync::Arc<dyn UserProcesses>> =
    std::sync::OnceLock::new();

/// Set what tmux runs go through. First call wins: the backend never changes under a running
/// daemon.
pub fn set_user_runner(runner: std::sync::Arc<dyn UserProcesses>) {
    let _ = USER_RUNNER.set(runner);
}

/// The installed runner, when one was set and it supervises this host.
fn brokered_runner() -> Option<&'static dyn UserProcesses> {
    USER_RUNNER
        .get()
        .map(AsRef::as_ref)
        .filter(|runner| runner.is_supervised())
}
use tddy_daemon_kernel_privilege::spawn_path_extra_for_home;
use tddy_rpc::Status;
use tddy_terminal_rpc_api::api::TmuxSession;

pub(crate) mod pane;
pub mod pane_env;
pub(crate) mod session;
pub mod session_options;

#[cfg(test)]
use pane::remain_on_exit_args;
pub use pane::{capture_final_screen, pane_state, PaneState};
pub use session_options::{
    create_tddy_tmux_session, ensure_tmux_new_tab_session, history_limit_args, mouse_on_args,
    tddy_session_creation_steps, TDDY_BOOT_WINDOW, TDDY_TMUX_HISTORY_LIMIT,
};

/// The environment variable that names the tmux binary, as `TDDY_CLAUDE_BINARY` names Claude's.
pub const TMUX_BINARY_ENV: &str = "TDDY_TMUX_BINARY";

/// The `list-sessions` format [`parse_list_sessions`] reads: name, windows, attached clients.
pub const LIST_SESSIONS_FORMAT: &str = "#{session_name}\t#{session_windows}\t#{session_attached}";

/// The tmux client flag that keeps [`LIST_SESSIONS_FORMAT`]'s tabs: without a UTF-8 locale (a
/// daemon under systemd, a Bazel test) the client prints each tab as `_`, and no line parses.
pub const UTF8_CLIENT_FLAG: &str = "-u";

/// The tmux binary this daemon runs: `TDDY_TMUX_BINARY` when set and non-empty, else `tmux` on
/// the daemon's `PATH`.
pub fn tmux_binary() -> String {
    match std::env::var(TMUX_BINARY_ENV) {
        Ok(binary) if !binary.is_empty() => binary,
        _ => "tmux".to_string(),
    }
}

/// The argv of a tab's client attached to exactly `name` (`=` stops tmux matching a prefix).
pub fn tmux_attach_argv(binary: &str, name: &str) -> Vec<String> {
    vec![
        binary.to_string(),
        "-T".to_string(),
        "clipboard".to_string(),
        "attach-session".to_string(),
        "-t".to_string(),
        format!("={name}"),
    ]
}

/// A tmux session name a "tmux-new" tab may create: trimmed, non-empty, and free of the `:` and `.`
/// tmux reads as target separators. Anything else is `INVALID_ARGUMENT`.
pub fn tmux_session_name(raw: &str) -> Result<String, Status> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(Status::invalid_argument("a new tmux session needs a name"));
    }
    if name.contains([':', '.']) {
        return Err(Status::invalid_argument(format!(
            "a tmux session name may not contain ':' or '.': {name:?}"
        )));
    }
    Ok(name.to_string())
}

/// The sessions `tmux list-sessions -F LIST_SESSIONS_FORMAT` printed.
///
/// tmux prints exactly the format, one session per line, so a line without its three fields is not
/// a session and is skipped. The name comes first and may itself hold tabs, so the two counts are
/// read from the end of the line.
pub fn parse_list_sessions(stdout: &str) -> Vec<TmuxSession> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.rsplitn(3, '\t');
            let attached = fields.next()?.parse().ok()?;
            let windows = fields.next()?.parse().ok()?;
            let name = fields.next()?;
            Some(TmuxSession {
                name: name.to_string(),
                windows,
                attached,
            })
        })
        .collect()
}

/// The absolute path of `binary`: itself when absolute, else the first `PATH` entry holding an
/// executable of that name. The kernel's as-user spawn anchors a relative program to the daemon's
/// working directory, so a bare `tmux` has to be found here, on the daemon's `PATH`.
pub(crate) fn absolute_tmux(binary: &str) -> Result<PathBuf, Status> {
    let path = Path::new(binary);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let search = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&search)
        .map(|dir| dir.join(binary))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| Status::failed_precondition(format!("tmux ({binary}) is not installed")))
}

/// Whether this daemon can reach `os_user` for a tmux tab, decided before anything spawns: on a
/// supervised host the supervisor runs the user's tmux and their client
/// ([`brokered_runner`], `supervised_pty_backend_for`), so any user it maps is reachable; otherwise
/// [`ensure_reachable`] decides.
pub fn ensure_reachable_here(os_user: &str) -> Result<(), Status> {
    ensure_reachable_on(
        os_user,
        &EffectiveIdentity::current(),
        brokered_runner().is_some(),
    )
}

/// [`ensure_reachable_here`] for a daemon running as `current`, `supervised` or not.
pub fn ensure_reachable_on(
    os_user: &str,
    current: &EffectiveIdentity,
    supervised: bool,
) -> Result<(), Status> {
    if supervised {
        // The supervisor runs it as the user, or refuses a user it does not map: either way
        // nothing here runs it as this daemon.
        return Ok(());
    }
    ensure_reachable(os_user, current)
}

/// Whether this daemon can run a child as `os_user`, decided before anything spawns. A daemon that
/// is not root cannot become another user, and a tab must then be refused with the kernel's named
/// [`CannotBecomeUser`] error — never started as the daemon user.
pub fn ensure_reachable(os_user: &str, current: &EffectiveIdentity) -> Result<(), Status> {
    let target = resolve_target_account(os_user).map_err(Status::failed_precondition)?;
    plan_privilege_change_from(target, current)
        .map(|_| ())
        .map_err(|refusal| Status::failed_precondition(refusal.to_string()))
}

/// What `tmux list-sessions` said when it ran and exited non-zero: a missing server is an empty
/// listing, anything else is an error.
pub(crate) fn listing_failure(stderr: &str) -> Result<Vec<TmuxSession>, Status> {
    let lowered = stderr.to_lowercase();
    if lowered.contains("no server running") || lowered.contains("error connecting") {
        Ok(Vec::new())
    } else {
        Err(Status::internal(format!(
            "tmux list-sessions failed: {}",
            stderr.trim()
        )))
    }
}

/// Run `tmux list-sessions` as `os_user`, through `runner`. Blocking — an async caller wraps it in
/// `spawn_blocking`.
///
/// On an unsupervised host the child inherits the daemon's environment, `TMUX_TMPDIR` included, so
/// the daemon's own setting decides where tmux looks for the user's socket.
pub fn list_tmux_sessions_with_runner(
    os_user: &str,
    runner: &dyn UserProcesses,
) -> Result<Vec<TmuxSession>, Status> {
    let binary = absolute_tmux(&tmux_binary())?;
    let args = vec![
        UTF8_CLIENT_FLAG.to_string(),
        "list-sessions".to_string(),
        "-F".to_string(),
        LIST_SESSIONS_FORMAT.to_string(),
    ];
    if runner.is_supervised() {
        let output = runner.run_blocking(os_user, &binary, &args).map_err(|e| {
            Status::failed_precondition(format!("cannot run tmux as {os_user}: {e}"))
        })?;
        return if output.status == 0 {
            Ok(parse_list_sessions(&String::from_utf8_lossy(
                &output.stdout,
            )))
        } else {
            listing_failure("")
        };
    }
    let run = runner
        .run_output_as_user(os_user, &binary, &args)
        .map_err(|refusal| Status::failed_precondition(refusal_text(os_user, refusal)))?;
    let output = run.result.map_err(|e| {
        Status::failed_precondition(format!(
            "tmux ({}) could not be run: {e}",
            run.resolved_program.display()
        ))
    })?;
    if output.status.success() {
        Ok(parse_list_sessions(&String::from_utf8_lossy(
            &output.stdout,
        )))
    } else {
        listing_failure(&String::from_utf8_lossy(&output.stderr))
    }
}

/// Why an agent-session tmux operation failed: tmux could not be run as the user, or it refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxError {
    message: String,
}

impl TmuxError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for TmuxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for TmuxError {}

/// The prefix of an agent's tmux session name, before the session id's characters.
const AGENT_SESSION_NAME_PREFIX: &str = "tddy-";

/// The tmux session an agent session runs in: `tddy-` and the full session id.
///
/// The whole id, never a prefix: the leading characters of a UUIDv7 are the high bits of its
/// millisecond timestamp, so a prefix repeats across sessions started close together. The name is
/// derivable from the id alone, so it stays authoritative even when the session's metadata cannot
/// be read. tmux reads `:` and `.` as target separators, so each is replaced by `_` — the character
/// tmux itself substitutes when it names a session. Stable for a session id.
pub fn agent_tmux_session_name(session_id: &str) -> String {
    format!(
        "{AGENT_SESSION_NAME_PREFIX}{}",
        without_target_separators(session_id)
    )
}

/// `id` with each tmux target separator (`:` and `.`) replaced by `_`.
fn without_target_separators(id: &str) -> String {
    id.chars()
        .map(|c| if matches!(c, ':' | '.') { '_' } else { c })
        .collect()
}

/// The tmux session a tmux-wrapped agent **tab** runs in: `tddy-<session_id>-<terminal_id>`, with
/// `:` and `.` replaced as [`agent_tmux_session_name`] replaces them. Derivable from the two ids
/// alone, so a restarted daemon finds it without reading anything; the main's tmux session keeps
/// [`agent_tmux_session_name`], so tmux mains started before tabs could be wrapped still match.
pub fn agent_tab_tmux_session_name(session_id: &str, terminal_id: &str) -> String {
    format!(
        "{}-{}",
        agent_tmux_session_name(session_id),
        without_target_separators(terminal_id)
    )
}

/// The arguments of `tmux set-option` that let tmux-aware programs in session `name` copy to the
/// viewer: `set-option -t =<name>: allow-passthrough on`. Such a program wraps its OSC 52 write in
/// a tmux DCS passthrough, which tmux drops unless the window allows it — and drops it whatever
/// `set-clipboard` holds, so this is not covered by [`set_clipboard_on_args`]. `allow-passthrough`
/// is a window option, so the target is the session's current window (`:`), as
/// [`remain_on_exit_args`] does; `=` stops tmux matching a prefix.
pub fn allow_passthrough_args(name: &str) -> Vec<String> {
    vec![
        "set-option".to_string(),
        "-t".to_string(),
        format!("{}:", exact_target(name)),
        "allow-passthrough".to_string(),
        "on".to_string(),
    ]
}

/// The arguments of `tmux show-options` that read the server's `set-clipboard` value:
/// `show-options -s set-clipboard`.
pub fn show_set_clipboard_args() -> Vec<String> {
    vec![
        "show-options".to_string(),
        "-s".to_string(),
        "set-clipboard".to_string(),
    ]
}

/// The arguments of `tmux set-option` that forward plain OSC 52 writes from panes to clients:
/// `set-option -s set-clipboard on`. A plain write — what a program that knows nothing of tmux
/// prints — is swallowed under the default `external`: only tmux's own copies leave the server.
/// Server-wide at runtime: tmux offers no session-scoped knob (verified on 3.6a: a session target
/// is accepted but sets it globally anyway).
pub fn set_clipboard_on_args() -> Vec<String> {
    vec![
        "set-option".to_string(),
        "-s".to_string(),
        "set-clipboard".to_string(),
        "on".to_string(),
    ]
}

/// The value of `set-clipboard` in what `show-options -s set-clipboard` printed
/// (`set-clipboard <value>`), or `None` when it printed anything else.
pub fn parse_set_clipboard(stdout: &str) -> Option<&str> {
    stdout
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("set-clipboard "))
        .filter(|value| !value.is_empty())
}

/// Whether the server's `set-clipboard` value swallows plain OSC 52 writes from panes: only the
/// default `external` is upgraded to `on`. `on` needs nothing, an explicit `off` is the user's
/// hardening and is left alone, and an unreadable value is not touched.
pub fn set_clipboard_needs_enabling(current: Option<&str>) -> bool {
    current == Some("external")
}

pub use crate::tmux::session::{
    kill_tmux_session, kill_tmux_session_logged, pane_pid, pane_pid_and_start,
    start_agent_tmux_session, start_agent_tmux_session_via_shell, tmux_session_alive,
    tmux_session_lives, AgentTmuxStart,
};

/// The `=`-prefixed target that names exactly `name`, not a session whose name it starts with.
fn exact_target(name: &str) -> String {
    format!("={name}")
}

/// Whether tmux's error says there is no session to kill. The session is absent, or the server that
/// would hold it is gone: a server exits with its last session, and the socket it leaves behind is
/// then reported as "no server running", or is missing altogether. A server still on its way out
/// after its last session answers "no current target": it holds no session at all, and a client that
/// connected just as the server went away says the server "exited unexpectedly".
fn reports_no_session(stderr: &str) -> bool {
    let lowered = stderr.to_lowercase();
    lowered.contains("no server running")
        || lowered.contains("no current target")
        || lowered.contains("server exited unexpectedly")
        || lowered.contains("can't find session")
        || lowered.contains("session not found")
        || (lowered.contains("error connecting") && lowered.contains("no such file"))
}

/// What a tmux run wrote to stderr, trimmed.
fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

/// Convert a brokered [`tddy_spawn_api::api::user_processes::UserRunOutput`] into a
/// [`std::process::Output`], encoding the exit code into the Unix wait-status byte and preserving
/// `stderr` so `reports_no_session` can classify `"no server running"`.
pub fn output_from_brokered_run(
    output: tddy_spawn_api::api::user_processes::UserRunOutput,
) -> std::process::Output {
    std::process::Output {
        status: exit_status_from_code(output.status),
        stdout: output.stdout,
        stderr: output.stderr,
    }
}

/// Encode a plain exit code from `UserRunOutput` into a Unix [`std::process::ExitStatus`].
///
/// Non-negative exit codes live in the high byte of a POSIX wait status (`(code & 0xff) << 8`);
/// passing a plain exit code straight to `ExitStatus::from_raw(code)` misclassifies exit code 1 as
/// killed by `SIGHUP` (`status.code() == None`).
fn exit_status_from_code(code: i32) -> std::process::ExitStatus {
    use std::os::unix::process::ExitStatusExt as _;
    if code >= 0 {
        std::process::ExitStatus::from_raw((code & 0xff) << 8)
    } else {
        std::process::ExitStatus::from_raw(code)
    }
}

/// Run tmux as `os_user` with `args`, and hand back its output. A run that cannot happen — as that
/// user, or at all — is a [`TmuxError`] naming why; nothing runs as this daemon's own user instead.
fn run_tmux_as_user(os_user: &str, args: &[String]) -> Result<std::process::Output, TmuxError> {
    let binary = installed_tmux()?;
    run_tmux_through(USER_RUNNER.get().map(AsRef::as_ref), &binary, os_user, args)
}

/// The absolute path of the tmux this daemon runs.
fn installed_tmux() -> Result<PathBuf, TmuxError> {
    absolute_tmux(&tmux_binary()).map_err(|refusal| TmuxError::new(refusal.message()))
}

/// Why `runner` did not start tmux as `os_user`, as the caller reads it.
fn refusal_text(os_user: &str, refusal: UserRunRefused) -> String {
    match refusal {
        UserRunRefused::CannotBecomeUser(text) => text,
        UserRunRefused::NotPrepared(text) => format!("cannot run tmux as {os_user}: {text}"),
    }
}

/// [`run_tmux_as_user`] with the tmux at `binary`, through `runner`.
fn run_tmux_through(
    runner: Option<&dyn UserProcesses>,
    binary: &Path,
    os_user: &str,
    args: &[String],
) -> Result<std::process::Output, TmuxError> {
    let runner = runner.ok_or_else(|| {
        TmuxError::new(format!(
            "cannot run tmux as {os_user}: no runner for user processes was installed"
        ))
    })?;
    if runner.is_supervised() {
        let output = runner
            .run_blocking(os_user, binary, args)
            .map_err(|e| TmuxError::new(format!("cannot run tmux as {os_user}: {e}")))?;
        return Ok(output_from_brokered_run(output));
    }
    let run = runner
        .run_output_as_user(os_user, binary, args)
        .map_err(|refusal| TmuxError::new(refusal_text(os_user, refusal)))?;
    run.result.map_err(|e| {
        TmuxError::new(format!(
            "tmux ({}) could not be run: {e}",
            run.resolved_program.display()
        ))
    })
}

/// The environment of a pane run as `account`: the target user's `HOME` and configured `PATH`, as
/// the PTY runtime gives a child it runs as that user, with `env` on top. A pane inherits the tmux
/// server's environment, and that was taken from whichever client started the server, so the
/// user's own `HOME` and `PATH` are set on the pane explicitly.
///
/// `PATH` merges rather than overrides: a launch `env` carrying `PATH` (the session `bin`
/// directory a session-pointer launch prepends) keeps its entries first, with the pane default
/// behind them — otherwise the pane would lose the user's configured `PATH` and the agent binary
/// it resolves through it.
fn pane_environment(
    fs: &dyn tddy_fs_contract::Fs,
    account: &ResolvedPtyUser,
    env: &[(String, String)],
) -> Vec<(String, String)> {
    let home = PathBuf::from(&account.home_dir);
    let path_extra = spawn_path_extra_for_home(fs, &home);
    let mut pane = pty_user_env_overrides(&home, path_extra.as_deref());
    if let Some((_, launch_path)) = env.iter().find(|(key, _)| key == "PATH") {
        if let Some((_, default_path)) = pane.iter_mut().find(|(key, _)| key == "PATH") {
            *default_path = format!("{launch_path}:{default_path}");
        }
    }
    pane.retain(|(key, _)| key == "PATH" || !env.iter().any(|(set, _)| set == key));
    pane.extend(env.iter().filter(|(key, _)| key != "PATH").cloned());
    pane
}

#[cfg(test)]
mod tests {
    use super::pane::capture_pane_args;
    use super::*;

    #[test]
    fn a_tab_tmux_session_is_named_by_its_session_and_terminal_ids() {
        // When
        let name = agent_tab_tmux_session_name("019a-session", "019b-tab");

        // Then
        assert_eq!(name, "tddy-019a-session-019b-tab");
    }

    #[test]
    fn a_server_left_with_no_session_reports_no_session_to_kill() {
        // Given what tmux answers a kill while it holds no session at all
        let stderr = "no current target";

        // When
        let no_session = reports_no_session(stderr);

        // Then
        assert!(no_session);
    }

    #[test]
    fn a_server_that_exits_under_a_probe_reports_no_session() {
        // Given what a tmux client says when the server quits between its connect and the answer
        let stderr = "server exited unexpectedly";

        // When
        let no_session = reports_no_session(stderr);

        // Then
        assert!(no_session);
    }

    #[test]
    fn a_tab_tmux_session_name_holds_no_tmux_target_separators() {
        // When
        let name = agent_tab_tmux_session_name("host:1.2", "tab.3");

        // Then
        assert_eq!(name, "tddy-host_1_2-tab_3");
    }

    fn pane_path_of(pane: &[(String, String)]) -> &str {
        pane.iter()
            .find(|(key, _)| key == "PATH")
            .map(|(_, path)| path.as_str())
            .expect("the pane has a PATH")
    }

    #[test]
    fn a_launch_path_is_prepended_to_the_pane_default_instead_of_replacing_it() {
        // Given the pane default PATH and a launch env carrying the session bin dir
        let account = ResolvedPtyUser {
            uid: 501,
            gid: 20,
            home_dir: "/nonexistent-tddy-test-home".to_string(),
        };
        let env = vec![("PATH".to_string(), "/sessions/s1/bin".to_string())];

        // When
        let pane = pane_environment(&tddy_fs_testing::DiskFs, &account, &env);

        // Then the session bin dir leads, the pane default is still behind it, and PATH
        // appears exactly once
        let path = pane_path_of(&pane);
        assert!(path.starts_with("/sessions/s1/bin:"), "{path}");
        assert!(
            path.ends_with(&tddy_daemon_kernel_privilege::merge_spawn_child_path(None)),
            "{path}"
        );
        assert_eq!(pane.iter().filter(|(key, _)| key == "PATH").count(), 1);
    }

    #[test]
    fn a_pane_without_a_launch_path_keeps_the_pane_default() {
        // Given no PATH in the launch env
        let account = ResolvedPtyUser {
            uid: 501,
            gid: 20,
            home_dir: "/nonexistent-tddy-test-home".to_string(),
        };

        // When
        let pane = pane_environment(&tddy_fs_testing::DiskFs, &account, &[]);

        // Then the pane default stands alone
        assert_eq!(
            pane_path_of(&pane),
            tddy_daemon_kernel_privilege::merge_spawn_child_path(None),
        );
    }

    #[test]
    fn a_tmux_run_with_no_runner_installed_is_refused_and_says_why() {
        // When
        let refused = run_tmux_through(None, Path::new("/usr/bin/tmux"), "ada", &[])
            .expect_err("a run with no runner is refused");

        // Then
        assert_eq!(
            refused.to_string(),
            "cannot run tmux as ada: no runner for user processes was installed"
        );
    }

    #[test]
    fn remain_on_exit_is_set_on_exactly_the_named_session() {
        assert_eq!(
            remain_on_exit_args("tddy-1234abcd"),
            vec![
                "set-option",
                "-t",
                "=tddy-1234abcd:",
                "remain-on-exit",
                "on"
            ]
        );
    }

    #[test]
    fn the_final_screen_is_the_whole_scrollback_of_exactly_the_named_session() {
        assert_eq!(
            capture_pane_args("tddy-1234abcd"),
            vec!["capture-pane", "-p", "-S", "-", "-t", "=tddy-1234abcd:"]
        );
    }

    #[test]
    fn the_listing_reads_name_windows_and_attached_clients_per_line() {
        // Given
        let stdout = "alpha\t3\t0\nbeta\t1\t2\n";

        // When
        let sessions = parse_list_sessions(stdout);

        // Then
        assert_eq!(
            sessions,
            vec![
                TmuxSession {
                    name: "alpha".to_string(),
                    windows: 3,
                    attached: 0,
                },
                TmuxSession {
                    name: "beta".to_string(),
                    windows: 1,
                    attached: 2,
                },
            ]
        );
    }

    #[test]
    fn a_session_name_with_spaces_is_kept_whole() {
        // Given
        let stdout = "my work\t2\t1\n";

        // When
        let sessions = parse_list_sessions(stdout);

        // Then
        assert_eq!(sessions[0].name, "my work");
    }

    #[test]
    fn an_empty_listing_has_no_sessions() {
        assert_eq!(parse_list_sessions(""), Vec::<TmuxSession>::new());
    }

    #[test]
    fn a_new_session_name_is_trimmed() {
        assert_eq!(tmux_session_name("  work ").unwrap(), "work");
    }

    #[test]
    fn an_empty_new_session_name_is_refused() {
        assert_eq!(
            tmux_session_name("   ").unwrap_err().code(),
            tddy_rpc::Code::InvalidArgument
        );
    }

    #[test]
    fn a_new_session_name_with_a_target_separator_is_refused() {
        for name in ["a:b", "a.b"] {
            assert_eq!(
                tmux_session_name(name).unwrap_err().code(),
                tddy_rpc::Code::InvalidArgument,
                "{name}"
            );
        }
    }

    #[test]
    fn a_tab_attaches_with_the_clipboard_feature_to_exactly_the_named_session() {
        // When
        let argv = tmux_attach_argv("/usr/bin/tmux", "alpha");

        // Then
        assert_eq!(
            argv,
            vec![
                "/usr/bin/tmux",
                "-T",
                "clipboard",
                "attach-session",
                "-t",
                "=alpha"
            ]
        );
    }

    #[test]
    fn a_supervised_daemon_reaches_a_user_it_cannot_become_through_its_supervisor() {
        // Given a supervised daemon running as an unprivileged account of its own
        let daemon = EffectiveIdentity {
            uid: 4242,
            gid: 4242,
            name: "tddy".to_string(),
        };

        // When a tab is asked for as another user
        let reached = ensure_reachable_on("root", &daemon, true);

        // Then the supervisor reaches them: the tab is not refused
        assert_eq!(
            reached.map_err(|refusal| refusal.message().to_string()),
            Ok(())
        );
    }

    #[test]
    fn an_unsupervised_daemon_still_refuses_a_user_it_cannot_become() {
        // Given an unsupervised daemon running as an unprivileged account
        let daemon = EffectiveIdentity {
            uid: 4242,
            gid: 4242,
            name: "tddy".to_string(),
        };

        // When a tab is asked for as another user
        let reached = ensure_reachable_on("root", &daemon, false);

        // Then it is refused: nothing would run it as that user
        assert_eq!(
            reached.map_err(|refusal| refusal.code()),
            Err(tddy_rpc::Code::FailedPrecondition)
        );
    }

    #[test]
    fn a_user_this_daemon_cannot_become_is_refused_naming_both_accounts() {
        // Given a daemon that runs as an unprivileged user other than root
        let daemon = EffectiveIdentity {
            uid: 4242,
            gid: 4242,
            name: "unprivileged".to_string(),
        };

        // When a tab is asked for as root
        let refusal = ensure_reachable("root", &daemon).unwrap_err();

        // Then it is refused, naming who runs and who was asked for
        assert_eq!(refusal.code(), tddy_rpc::Code::FailedPrecondition);
        assert!(
            refusal.message().contains("'unprivileged'"),
            "{}",
            refusal.message()
        );
        assert!(
            refusal.message().contains("'root'"),
            "{}",
            refusal.message()
        );
    }

    #[test]
    fn a_missing_server_lists_nothing() {
        // tmux says one of these, depending on whether the socket file exists
        for stderr in [
            "no server running on /tmp/tmux-1/default",
            "error connecting to /tmp/x (No such file)",
        ] {
            assert_eq!(listing_failure(stderr).unwrap(), Vec::<TmuxSession>::new());
        }
    }

    #[test]
    fn any_other_listing_failure_is_an_internal_error_carrying_what_tmux_said() {
        // When
        let refusal = listing_failure("  boom \n").unwrap_err();

        // Then
        assert_eq!(refusal.code(), tddy_rpc::Code::Internal);
        assert_eq!(refusal.message(), "tmux list-sessions failed: boom");
    }

    #[test]
    fn an_agent_tmux_session_is_named_after_the_full_session_id() {
        // When
        let name = agent_tmux_session_name("01900000-0000-7000-8000-0000000f5c01");

        // Then
        assert_eq!(name, "tddy-01900000-0000-7000-8000-0000000f5c01");
    }

    #[test]
    fn an_agent_tmux_session_name_is_a_valid_new_session_name() {
        // When
        let name = agent_tmux_session_name("0190.0000:ab-cdef");

        // Then
        assert!(name.starts_with("tddy-"), "{name}");
        assert!(!name.contains([':', '.']), "{name}");
    }

    #[test]
    fn the_creation_steps_put_no_environment_value_on_tmux_s_argv() {
        // Given a pane environment holding a secret
        let session_dir = tempfile::tempdir().unwrap();
        let env_file = pane_env::write_pane_env_file(
            &tddy_fs_testing::DiskFs,
            session_dir.path(),
            None,
            &[(
                "ANTHROPIC_AUTH_TOKEN".to_string(),
                "sk-sentinel-secret".to_string(),
            )],
        )
        .unwrap();
        let argv = ["/usr/bin/claude".to_string(), "--session-id".to_string()];

        // When
        let steps = tddy_session_creation_steps(
            "tddy-01900000",
            std::path::Path::new("/home/dev/feature"),
            &pane_env::pane_command(&env_file, &argv),
            false,
        );

        // Then the agent's window runs the pane command, and no step carries the environment value
        // (the pane reads its environment from the file, not from tmux's argv)
        let pane = pane_env::pane_command(&env_file, &argv);
        let window = steps
            .iter()
            .find(|step| step[0] == "new-window")
            .expect("a step makes the session's own window");
        let mut expected_tail = vec!["--".to_string()];
        expected_tail.extend(pane);
        assert_eq!(
            &window[window.len() - expected_tail.len()..],
            expected_tail.as_slice()
        );
        let printed = format!("{steps:?}");
        assert!(
            !printed.contains("sk-sentinel-secret"),
            "no environment value is on tmux's argv: {printed}"
        );
    }

    #[test]
    fn the_creation_steps_set_the_options_before_the_agents_window_exists() {
        // When
        let steps = tddy_session_creation_steps(
            "tddy-01900000",
            std::path::Path::new("/home/dev/feature"),
            &["/usr/bin/claude".to_string()],
            false,
        );

        // Then the session is born on the placeholder window, given its history limit and mouse
        // before the window that runs the agent is made, and the placeholder killed
        assert_eq!(
            steps,
            vec![
                vec![
                    "new-session",
                    "-d",
                    "-s",
                    "tddy-01900000",
                    "-n",
                    "tddy-boot"
                ],
                vec![
                    "set-option",
                    "-t",
                    "=tddy-01900000:",
                    "history-limit",
                    "10000"
                ],
                vec!["set-option", "-t", "=tddy-01900000:", "mouse", "on"],
                vec![
                    "new-window",
                    "-t",
                    "=tddy-01900000:",
                    "-c",
                    "/home/dev/feature",
                    "--",
                    "/usr/bin/claude"
                ],
                vec!["kill-window", "-t", "=tddy-01900000:tddy-boot"],
            ]
        );
    }

    #[test]
    fn a_kept_pane_is_kept_by_the_same_invocation_that_makes_its_window() {
        // When
        let steps = tddy_session_creation_steps(
            "tddy-01900000",
            std::path::Path::new("/home/dev/feature"),
            &["/usr/bin/warp".to_string()],
            true,
        );

        // Then remain-on-exit is chained onto new-window, so an agent that exits at once cannot end
        // the window — and with the placeholder gone, the session and the server — before it is set
        let window = steps
            .iter()
            .find(|step| step[0] == "new-window")
            .expect("a step makes the session's own window");
        let mut expected_tail = vec![
            "--".to_string(),
            "/usr/bin/warp".to_string(),
            ";".to_string(),
        ];
        expected_tail.extend(remain_on_exit_args("tddy-01900000"));
        assert_eq!(
            &window[window.len() - expected_tail.len()..],
            expected_tail.as_slice()
        );
        assert_eq!(
            steps
                .iter()
                .filter(|step| step.contains(&"remain-on-exit".to_string()))
                .count(),
            1,
            "no later invocation sets it again"
        );
    }

    #[test]
    fn passing_through_is_enabled_on_exactly_the_named_session() {
        // When
        let args = allow_passthrough_args("tddy-1234abcd");

        // Then
        assert_eq!(
            args,
            vec![
                "set-option",
                "-t",
                "=tddy-1234abcd:",
                "allow-passthrough",
                "on"
            ]
        );
    }

    #[test]
    fn enabling_the_server_clipboard_sets_it_on_the_server() {
        // When
        let args = set_clipboard_on_args();

        // Then
        assert_eq!(args, vec!["set-option", "-s", "set-clipboard", "on"]);
    }

    #[test]
    fn reading_the_server_clipboard_asks_the_server() {
        // When
        let args = show_set_clipboard_args();

        // Then
        assert_eq!(args, vec!["show-options", "-s", "set-clipboard"]);
    }

    #[test]
    fn the_server_clipboard_value_is_read_from_what_show_printed() {
        // When
        let value = parse_set_clipboard("set-clipboard external\n");

        // Then
        assert_eq!(value, Some("external"));
    }

    #[test]
    fn anything_but_a_value_line_reads_as_no_value() {
        // When tmux answers nothing usable
        for stdout in ["", "bogus\n", "set-clipboard\n", "set-clipboard"] {
            // Then there is no value to act on
            assert_eq!(parse_set_clipboard(stdout), None, "{stdout:?}");
        }
    }

    #[test]
    fn only_the_default_external_is_upgraded_to_on() {
        // Given the values a server can hold
        for (current, needs) in [("external", true), ("on", false), ("off", false)] {
            // When asked whether the server's clipboard needs enabling
            // Then only the default is upgraded; an explicit off is the user's hardening
            assert_eq!(
                set_clipboard_needs_enabling(Some(current)),
                needs,
                "{current}"
            );
        }
    }

    #[test]
    fn an_unreadable_server_clipboard_is_left_alone() {
        // When the value could not be read
        // Then it is not touched
        assert!(!set_clipboard_needs_enabling(None));
    }
}
