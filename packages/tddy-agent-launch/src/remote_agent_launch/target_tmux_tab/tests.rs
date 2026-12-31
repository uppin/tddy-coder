//! Unit tests: the tmux of a target login (`#target-tmux` 2/2) — the listing asks the target's login
//! shell for tmux, then for its sessions, and what each answer means; the tab command makes its
//! session with tddy's options when none lives, then attaches, in the worktree through the login
//! shell.

// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_cli_sessions::tmux::LIST_SESSIONS_FORMAT;
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell, RemoteShellError};
use tddy_terminal_rpc_api::api::TmuxSession;

use super::{
    enable_target_tmux_clipboard, forwarded_agent_link, list_target_tmux_sessions,
    target_agent_tmux_tab_command, target_tmux_attach_command, target_tmux_tab_command,
    wait_for_dropped_clients_fragment, with_forwarded_agent_link,
};
use crate::remote_agent_launch::{
    remote_agent_pid_file, remote_agent_tmux_command, RemoteLaunchError,
};

const WORKTREE: &str = "/home/dev/repo/.worktrees/s1";

/// What the probe of tmux in [`WORKTREE`] runs on the target.
const PROBE_OF_TMUX: &str = r#"cd '/home/dev/repo/.worktrees/s1' && exec "${SHELL:-/bin/sh}" -lc 'command -v '"'"'tmux'"'"''"#;

/// What the listing of the target login's tmux sessions runs there.
fn listing_of_tmux() -> String {
    format!(
        r#"cd '/home/dev/repo/.worktrees/s1' && exec "${{SHELL:-/bin/sh}}" -lc 'exec tmux -u list-sessions -F '"'"'{LIST_SESSIONS_FORMAT}'"'"''"#
    )
}

/// A reachable target named `buildbox` whose login shell finds tmux.
fn a_target_with_tmux() -> InMemoryShell {
    let target = InMemoryShell::new("buildbox");
    target.answers(PROBE_OF_TMUX, ExecOutput::succeeded("/usr/bin/tmux\n"));
    target
}

#[tokio::test]
async fn the_listing_reads_the_target_logins_tmux_sessions() {
    // Given a target whose tmux holds two sessions
    let target = a_target_with_tmux();
    target.answers(
        listing_of_tmux(),
        ExecOutput::succeeded("work\t2\t1\nscratch\t1\t0\n"),
    );

    // When
    let listed = list_target_tmux_sessions(&target, Path::new(WORKTREE)).await;

    // Then it asked for tmux, then for its sessions, and lists both
    assert_eq!(
        (listed, target.commands_run()),
        (
            Ok(vec![
                TmuxSession {
                    name: "work".to_string(),
                    windows: 2,
                    attached: 1,
                },
                TmuxSession {
                    name: "scratch".to_string(),
                    windows: 1,
                    attached: 0,
                },
            ]),
            vec![PROBE_OF_TMUX.to_string(), listing_of_tmux()]
        )
    );
}

#[tokio::test]
async fn a_target_running_no_tmux_server_lists_no_sessions() {
    // Given a target with tmux and no tmux server
    let target = a_target_with_tmux();
    target.answers(
        listing_of_tmux(),
        ExecOutput::exited(1, "no server running on /tmp/tmux-1000/default\n"),
    );

    // When
    let listed = list_target_tmux_sessions(&target, Path::new(WORKTREE)).await;

    // Then
    assert_eq!(listed, Ok(Vec::new()));
}

#[tokio::test]
async fn a_target_whose_login_shell_finds_no_tmux_lists_tmux_not_on_target() {
    // Given a target whose login shell finds no tmux
    let target = InMemoryShell::new("buildbox");
    target.answers(PROBE_OF_TMUX, ExecOutput::exited(1, ""));

    // When
    let listed = list_target_tmux_sessions(&target, Path::new(WORKTREE)).await;

    // Then it is refused naming tmux, and no listing was asked for
    assert_eq!(
        (listed, target.commands_run()),
        (
            Err(RemoteLaunchError::TmuxNotOnTarget),
            vec![PROBE_OF_TMUX.to_string()]
        )
    );
}

#[test]
fn a_tmux_tab_makes_its_session_with_tddys_options_only_when_none_lives_then_attaches() {
    // When
    let command = target_tmux_tab_command(Path::new(WORKTREE), "work", None);

    // Then the session is made guarded by a has-session check and killed-placeholder order, and the
    // tab attaches rather than create-or-attach
    assert_eq!(
        command,
        r#"cd '/home/dev/repo/.worktrees/s1' && exec "${SHELL:-/bin/sh}" -lc 'tmux has-session -t '"'"'=work'"'"' 2>/dev/null || { tmux new-session -d -s '"'"'work'"'"' -n tddy-boot; tmux set-option -t '"'"'=work:'"'"' history-limit 10000; tmux set-option -t '"'"'=work:'"'"' mouse on; tmux new-window -t '"'"'=work:'"'"'; tmux kill-window -t '"'"'=work:tddy-boot'"'"'; }; exec tmux -T clipboard attach-session -t '"'"'=work'"'"''"#
    );
}

#[test]
fn a_tmux_tab_running_a_command_runs_it_in_its_new_sessions_window() {
    // When
    let command = target_tmux_tab_command(Path::new(WORKTREE), "tddy-s1-t1", Some("claude"));

    // Then
    assert_eq!(
        command,
        r#"cd '/home/dev/repo/.worktrees/s1' && exec "${SHELL:-/bin/sh}" -lc 'tmux has-session -t '"'"'=tddy-s1-t1'"'"' 2>/dev/null || { tmux new-session -d -s '"'"'tddy-s1-t1'"'"' -n tddy-boot; tmux set-option -t '"'"'=tddy-s1-t1:'"'"' history-limit 10000; tmux set-option -t '"'"'=tddy-s1-t1:'"'"' mouse on; tmux new-window -t '"'"'=tddy-s1-t1:'"'"' '"'"'claude'"'"'; tmux kill-window -t '"'"'=tddy-s1-t1:tddy-boot'"'"'; }; exec tmux -T clipboard attach-session -t '"'"'=tddy-s1-t1'"'"''"#
    );
}

#[test]
fn an_agent_tab_makes_its_session_with_tddys_options_or_attaches_with_forwarding_enabled() {
    // When
    let command = target_agent_tmux_tab_command(Path::new(WORKTREE), "tddy-s1-t1", "claude");

    // Then it first waits for the dropped client, makes the session with tddy's options when none
    // lives (a living one is left as it is by the guard), enables forwarding on it either way, and
    // attaches as a clipboard client
    assert_eq!(
        command,
        r#"cd '/home/dev/repo/.worktrees/s1' && exec "${SHELL:-/bin/sh}" -lc 'n=0; while [ -n "$(tmux list-clients -t '"'"'=tddy-s1-t1'"'"' 2>/dev/null)" ]; do if [ "$n" -ge 100 ]; then echo '"'"'tddy: a client is still attached to tmux session tddy-s1-t1; attaching anyway'"'"' >&2; break; fi; n=$((n+1)); sleep 0.1; done; tmux has-session -t '"'"'=tddy-s1-t1'"'"' 2>/dev/null || { tmux new-session -d -s '"'"'tddy-s1-t1'"'"' -n tddy-boot; tmux set-option -t '"'"'=tddy-s1-t1:'"'"' history-limit 10000; tmux set-option -t '"'"'=tddy-s1-t1:'"'"' mouse on; tmux new-window -t '"'"'=tddy-s1-t1:'"'"' '"'"'claude'"'"'; tmux kill-window -t '"'"'=tddy-s1-t1:tddy-boot'"'"'; }; tmux set-option -t '"'"'=tddy-s1-t1:'"'"' allow-passthrough on 2>/dev/null; if [ "$(tmux show-options -s set-clipboard 2>/dev/null)" = "set-clipboard external" ]; then tmux set-option -s set-clipboard on 2>/dev/null; fi; exec tmux -T clipboard attach-session -t '"'"'=tddy-s1-t1'"'"''"#
    );
}

/// A stand-in `tmux` that records every call's arguments, then answers like a target's tmux:
/// `has-session` says a session lives only when `FAKE_SESSION_LIVES` is 1 (otherwise it exits 1, the
/// gone answer the creation guard skips on), `show-options` prints the `FAKE_SET_CLIPBOARD` value,
/// `set-option` succeeds, `new-window` given a command runs it with `sh -c` (in the caller's
/// working directory) as tmux runs a window's command, `list-clients` lists one client for its
/// first `FAKE_ATTACHED_POLLS` calls and nothing after (a dropped client tmux has not reaped yet),
/// and `attach-session` names its session instead of attaching, so the command under test ends.
/// A stand-in `sleep` beside it records its call and returns at once, so a bounded wait costs no
/// time.
///
/// The three stubs are written through [`write_executable_script`], which never holds a write fd
/// to them in this process: a sibling test's fork would carry one into a forked worker, and the
/// stub's exec would then answer `ETXTBSY` for as long as that worker lived — seen once in twenty
/// parallel runs as a command whose stand-ins never ran at all.
fn a_recording_tmux() -> (tempfile::TempDir, PathBuf) {
    use tddy_testing_commons::stub_scripts::write_executable_script;
    let dir = tempfile::tempdir().expect("a directory for the stand-in tmux");
    let log = dir.path().join("tmux.log");
    let tmux = dir.path().join("tmux");
    write_executable_script(
        &tmux,
        r#"#!/bin/sh
echo "$@" >> "$FAKE_TMUX_LOG"
while [ "${1#-}" != "$1" ]; do
  case "$1" in -T) shift 2;; *) shift;; esac
done
case "$1" in
  has-session) [ "${FAKE_SESSION_LIVES:-0}" = 1 ];;
  show-options) echo "set-clipboard ${FAKE_SET_CLIPBOARD:-external}";;
  set-option) exit 0;;
  list-clients)
    polls=$(cat "$FAKE_TMUX_LOG.clients" 2>/dev/null || echo 0)
    if [ "$polls" -lt "${FAKE_ATTACHED_POLLS:-0}" ]; then
      echo $((polls + 1)) > "$FAKE_TMUX_LOG.clients"
      echo "/dev/pts/3: $3 [80x24 xterm-256color] (utf8)"
    fi;;
  new-window) if [ $# -ge 4 ]; then for a; do last=$a; done; /bin/sh -c "$last"; fi;;
  attach-session) echo "attached to $3";;
esac
"#,
    );
    let sleep = dir.path().join("sleep");
    write_executable_script(
        &sleep,
        "#!/bin/sh\necho \"sleep $*\" >> \"$FAKE_TMUX_LOG\"\n",
    );
    // The target's login shell (`$SHELL -lc`), standing in without reading `/etc/profile`: on
    // macOS that runs `path_helper`, which puts the system's directories (and Homebrew's real
    // tmux) ahead of the stand-in's, so the recording tmux would never be called.
    let login_shell = dir.path().join("login-shell");
    write_executable_script(
        &login_shell,
        "#!/bin/sh\n[ \"$1\" = -lc ] || [ \"$1\" = -c ] || exit 64\nexec /bin/sh -c \"$2\"\n",
    );
    (dir, log)
}

/// What running `command` answers on a target with [`a_recording_tmux`] first on its `PATH`: its
/// output, and the tmux calls it made, in order.
fn run_with_a_recording_tmux(
    command: &str,
    extra_env: &[(&str, &str)],
) -> (std::process::Output, Vec<String>) {
    let (fake, log) = a_recording_tmux();
    let mut run = std::process::Command::new("/bin/sh");
    run.arg("-c")
        .arg(command)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", fake.path().display()))
        .env("FAKE_TMUX_LOG", &log)
        .env("SHELL", fake.path().join("login-shell"));
    for (key, value) in extra_env {
        run.env(key, value);
    }
    let output = run.output().expect("a shell runs on this host");
    // Every caller's command is meant to succeed; a failure here is named with what the target's
    // shell saw, so a silent no-output run — nothing in the log, nothing on stdout — is diagnosed
    // rather than guessed at.
    assert!(
        output.status.success(),
        "the command failed {:?}: stderr {}, stdout {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    let calls = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    (output, calls)
}

/// A directory standing for a worktree on the target, by its path.
fn a_worktree() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temp dir");
    let worktree = dir.path().join("s1");
    std::fs::create_dir_all(&worktree).expect("the worktree exists");
    (dir, worktree)
}

#[test]
fn an_agent_tab_command_makes_its_session_with_tddys_options_then_enables_forwarding_and_attaches()
{
    // Given an agent tab's command on a fresh target whose tmux holds the default clipboard
    let (_dir, worktree) = a_worktree();
    let command = target_agent_tmux_tab_command(&worktree, "tddy-s1-t1", "echo hi");

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[]);

    // Then it made the session on the placeholder window, gave it the history limit and the mouse
    // before the window running the agent, killed the placeholder, enabled forwarding on it, and
    // attached to it
    assert_eq!(
        calls,
        vec![
            "list-clients -t =tddy-s1-t1",
            "has-session -t =tddy-s1-t1",
            "new-session -d -s tddy-s1-t1 -n tddy-boot",
            "set-option -t =tddy-s1-t1: history-limit 10000",
            "set-option -t =tddy-s1-t1: mouse on",
            "new-window -t =tddy-s1-t1: echo hi",
            "kill-window -t =tddy-s1-t1:tddy-boot",
            "set-option -t =tddy-s1-t1: allow-passthrough on",
            "show-options -s set-clipboard",
            "set-option -s set-clipboard on",
            "-T clipboard attach-session -t =tddy-s1-t1",
        ]
    );
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("attached to =tddy-s1-t1"),
        "the client attached: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn an_agent_tab_command_leaves_an_explicitly_disabled_server_clipboard_off() {
    // Given an agent tab's command on a fresh target whose clipboard a user hardened off
    let (_dir, worktree) = a_worktree();
    let command = target_agent_tmux_tab_command(&worktree, "tddy-s1-t1", "echo hi");

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[("FAKE_SET_CLIPBOARD", "off")]);

    // Then it made the session with tddy's options, passed through on the window but set nothing
    // server-wide, and attached
    assert_eq!(
        calls,
        vec![
            "list-clients -t =tddy-s1-t1",
            "has-session -t =tddy-s1-t1",
            "new-session -d -s tddy-s1-t1 -n tddy-boot",
            "set-option -t =tddy-s1-t1: history-limit 10000",
            "set-option -t =tddy-s1-t1: mouse on",
            "new-window -t =tddy-s1-t1: echo hi",
            "kill-window -t =tddy-s1-t1:tddy-boot",
            "set-option -t =tddy-s1-t1: allow-passthrough on",
            "show-options -s set-clipboard",
            "-T clipboard attach-session -t =tddy-s1-t1",
        ]
    );
    assert!(output.status.success());
}

#[test]
fn an_agent_tab_command_attaches_when_its_session_already_lives() {
    // Given an agent tab's command on a target whose session already lives
    let (_dir, worktree) = a_worktree();
    let command = target_agent_tmux_tab_command(&worktree, "tddy-s1-t1", "echo hi");

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[("FAKE_SESSION_LIVES", "1")]);

    // Then the guard makes nothing, forwarding is still enabled on the live session, and the
    // client attaches
    assert_eq!(
        calls,
        vec![
            "list-clients -t =tddy-s1-t1",
            "has-session -t =tddy-s1-t1",
            "set-option -t =tddy-s1-t1: allow-passthrough on",
            "show-options -s set-clipboard",
            "set-option -s set-clipboard on",
            "-T clipboard attach-session -t =tddy-s1-t1",
        ]
    );
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("attached to =tddy-s1-t1"),
        "the client attached: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

/// The main agent's argv in [`the_main_agents_session`]: it prints its working directory and an
/// argument with a quote in it.
fn an_agent_printing_where_it_runs() -> Vec<String> {
    ["sh", "-c", "/bin/pwd -P; echo \"$0\"", "it's up"]
        .iter()
        .map(|word| word.to_string())
        .collect()
}

/// `calls` with the agent window's command — the agent's whole login exec — elided to `<agent>`,
/// so an assertion reads the order of the tmux calls.
fn with_the_agent_elided(calls: Vec<String>) -> Vec<String> {
    calls
        .into_iter()
        .map(|call| match call.strip_prefix("new-window -t =tddy-s1: ") {
            Some(_) => "new-window -t =tddy-s1: <agent>".to_string(),
            None => call,
        })
        .collect()
}

#[test]
fn a_target_main_agent_makes_its_session_with_tddys_options_then_attaches() {
    // Given the main agent's tmux command for session s1, on a target where tddy-s1 does not live
    let (_dir, worktree) = a_worktree();
    let worktree = std::fs::canonicalize(&worktree).expect("the worktree resolves");
    let command =
        remote_agent_tmux_command(&worktree, "s1", &an_agent_printing_where_it_runs(), &[]);

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[]);

    // Then it made the session on the placeholder window, gave it the history limit and the mouse
    // before the window running the agent, killed the placeholder and attached to it
    assert_eq!(
        with_the_agent_elided(calls),
        vec![
            "list-clients -t =tddy-s1",
            "has-session -t =tddy-s1",
            "new-session -d -s tddy-s1 -n tddy-boot",
            "set-option -t =tddy-s1: history-limit 10000",
            "set-option -t =tddy-s1: mouse on",
            "new-window -t =tddy-s1: <agent>",
            "kill-window -t =tddy-s1:tddy-boot",
            "-T clipboard attach-session -t =tddy-s1",
        ]
    );
    // And the agent ran in the worktree with its argument intact, and no pid file was written
    assert_eq!(
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            worktree.join(remote_agent_pid_file("s1")).exists()
        ),
        (
            format!("{}\nit's up\nattached to =tddy-s1\n", worktree.display()),
            false
        )
    );
}

#[test]
fn a_target_main_agent_attaches_to_its_living_session_without_starting_the_agent_again() {
    // Given the main agent's tmux command for session s1, on a target where tddy-s1 lives
    let (_dir, worktree) = a_worktree();
    let command =
        remote_agent_tmux_command(&worktree, "s1", &an_agent_printing_where_it_runs(), &[]);

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[("FAKE_SESSION_LIVES", "1")]);

    // Then the guard made nothing and set no option, and the client attached to the living session;
    // the agent never ran a second time
    assert_eq!(
        (calls, String::from_utf8_lossy(&output.stdout).into_owned()),
        (
            vec![
                "list-clients -t =tddy-s1".to_string(),
                "has-session -t =tddy-s1".to_string(),
                "-T clipboard attach-session -t =tddy-s1".to_string(),
            ],
            "attached to =tddy-s1\n".to_string()
        )
    );
}

/// The tmux calls and `sleep`s a command made while it waited for a client to leave `name`:
/// `waits` polls that listed one, each followed by a pause, then the poll that listed none.
fn waited_for_a_client_to_leave(name: &str, waits: usize) -> Vec<String> {
    let poll = format!("list-clients -t ={name}");
    let mut calls = Vec::new();
    for _ in 0..waits {
        calls.push(poll.clone());
        calls.push("sleep 0.1".to_string());
    }
    calls.push(poll);
    calls
}

#[test]
fn a_re_attach_waits_for_the_dropped_client_to_leave_before_it_attaches() {
    // Given a re-attach to tddy-s1 on a target whose tmux still lists the dropped client for two
    // more polls
    let (_dir, worktree) = a_worktree();
    let command = target_tmux_attach_command(&worktree, "tddy-s1");

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[("FAKE_ATTACHED_POLLS", "2")]);

    // Then it polled every 0.1 s until no client was listed, and only then attached, quietly
    let mut expected = waited_for_a_client_to_leave("tddy-s1", 2);
    expected.push("-T clipboard attach-session -t =tddy-s1".to_string());
    assert_eq!(
        (calls, String::from_utf8_lossy(&output.stderr).into_owned()),
        (expected, String::new())
    );
}

#[test]
fn a_re_attach_attaches_at_once_when_no_client_is_attached() {
    // Given a re-attach to tddy-s1 on a target whose tmux lists no client for it
    let (_dir, worktree) = a_worktree();
    let command = target_tmux_attach_command(&worktree, "tddy-s1");

    // When the command runs there
    let (output, calls) = run_with_a_recording_tmux(&command, &[]);

    // Then one poll, no pause, and the attach
    assert_eq!(
        (calls, String::from_utf8_lossy(&output.stderr).into_owned()),
        (
            vec![
                "list-clients -t =tddy-s1".to_string(),
                "-T clipboard attach-session -t =tddy-s1".to_string(),
            ],
            String::new()
        )
    );
}

#[test]
fn the_wait_attaches_anyway_with_a_warning_when_a_client_stays_attached_past_its_bound() {
    // Given a wait of 3 pauses for tddy-s1, then the attach, on a target whose tmux keeps listing
    // a client (the attach commands bound it at `DROPPED_CLIENT_WAIT_POLLS`; 3 keeps the run short)
    let command = format!(
        "{}; exec tmux -T clipboard attach-session -t '=tddy-s1'",
        wait_for_dropped_clients_fragment("tddy-s1", 3)
    );

    // When the command runs there
    let (output, calls) =
        run_with_a_recording_tmux(&command, &[("FAKE_ATTACHED_POLLS", "1000000")]);

    // Then it gave up after the bound — one poll more than pauses — warned naming the session, and
    // attached anyway
    let mut expected = waited_for_a_client_to_leave("tddy-s1", 3);
    expected.push("-T clipboard attach-session -t =tddy-s1".to_string());
    assert_eq!(
        (calls, String::from_utf8_lossy(&output.stderr).into_owned()),
        (
            expected,
            "tddy: a client is still attached to tmux session tddy-s1; attaching anyway\n"
                .to_string()
        )
    );
}

#[test]
fn a_target_main_agent_waits_for_the_dropped_client_before_it_makes_or_attaches_its_session() {
    // Given the main agent's tmux command for session s1 (a Resume), on a target whose tddy-s1
    // lives and still lists the dropped client for one more poll
    let (_dir, worktree) = a_worktree();
    let command =
        remote_agent_tmux_command(&worktree, "s1", &an_agent_printing_where_it_runs(), &[]);

    // When the command runs there
    let (_output, calls) = run_with_a_recording_tmux(
        &command,
        &[("FAKE_SESSION_LIVES", "1"), ("FAKE_ATTACHED_POLLS", "1")],
    );

    // Then it waited for the client to leave before the guard and the attach
    let mut expected = waited_for_a_client_to_leave("tddy-s1", 1);
    expected.push("has-session -t =tddy-s1".to_string());
    expected.push("-T clipboard attach-session -t =tddy-s1".to_string());
    assert_eq!(calls, expected);
}

#[test]
fn an_agent_tab_waits_for_the_dropped_client_before_it_makes_or_attaches_its_session() {
    // Given an agent tab's command (a Resume) on a target whose tddy-s1-t1 lives and still lists
    // the dropped client for one more poll
    let (_dir, worktree) = a_worktree();
    let command = target_agent_tmux_tab_command(&worktree, "tddy-s1-t1", "echo hi");

    // When the command runs there
    let (_output, calls) = run_with_a_recording_tmux(
        &command,
        &[("FAKE_SESSION_LIVES", "1"), ("FAKE_ATTACHED_POLLS", "1")],
    );

    // Then it waited for the client to leave before the guard, the forwarding and the attach
    let mut expected = waited_for_a_client_to_leave("tddy-s1-t1", 1);
    expected.extend(
        [
            "has-session -t =tddy-s1-t1",
            "set-option -t =tddy-s1-t1: allow-passthrough on",
            "show-options -s set-clipboard",
            "set-option -s set-clipboard on",
            "-T clipboard attach-session -t =tddy-s1-t1",
        ]
        .map(String::from),
    );
    assert_eq!(calls, expected);
}

#[test]
fn a_tmux_tab_on_a_persons_session_never_waits_for_its_clients() {
    // Given a tab attaching to a person's own tmux session `work`, which the person has a client
    // attached to
    let (_dir, worktree) = a_worktree();
    let command = target_tmux_tab_command(&worktree, "work", None);

    // When the command runs there
    let (_output, calls) = run_with_a_recording_tmux(
        &command,
        &[("FAKE_SESSION_LIVES", "1"), ("FAKE_ATTACHED_POLLS", "5")],
    );

    // Then it never asked for the session's clients: the guard, then the attach
    assert_eq!(
        calls,
        vec![
            "has-session -t =work",
            "-T clipboard attach-session -t =work",
        ]
    );
}

/// What enabling the clipboard on the target's tmux session `tddy-s1` runs there.
fn enablement_of_tddy_s1() -> String {
    r#"exec "${SHELL:-/bin/sh}" -lc 'tmux set-option -t '"'"'=tddy-s1:'"'"' allow-passthrough on 2>/dev/null; if [ "$(tmux show-options -s set-clipboard 2>/dev/null)" = "set-clipboard external" ]; then tmux set-option -s set-clipboard on 2>/dev/null; fi'"#
        .to_string()
}

#[tokio::test]
async fn enabling_the_clipboard_on_a_target_runs_through_its_login_shell() {
    // Given a target
    let target = InMemoryShell::new("buildbox");
    target.answers(enablement_of_tddy_s1(), ExecOutput::succeeded(""));

    // When
    let enabled = enable_target_tmux_clipboard(&target, "tddy-s1").await;

    // Then it ran the enablement there, and only there
    assert_eq!(
        (enabled, target.commands_run()),
        (Ok(()), vec![enablement_of_tddy_s1()])
    );
}

#[tokio::test]
async fn a_failed_enable_on_a_target_is_the_shells_error() {
    // Given a target whose enablement fails
    let target = InMemoryShell::new("buildbox");
    target.answers(
        enablement_of_tddy_s1(),
        ExecOutput::exited(1, "error connecting to /tmp/x (No such file)"),
    );

    // When
    let enabled = enable_target_tmux_clipboard(&target, "tddy-s1").await;

    // Then it is the shell's error
    assert_eq!(
        enabled,
        Err(RemoteLaunchError::Shell(RemoteShellError::Exited {
            status: 1,
            stderr: "error connecting to /tmp/x (No such file)".to_string(),
        }))
    );
}

// ── the forwarded agent link (`#target-key` 1/3) ─────────────────────────────────────────────

/// A target login's home, empty, under a short path: a socket path must stay well under the
/// platform's limit, so `/tmp`, not the platform's long temp root.
fn a_target_home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("tk-home")
        .tempdir_in("/tmp")
        .expect("a home for the target login")
}

/// What `command` prints, run by the target's shell as a connection forwarding the agent socket
/// `forwarded` would run it, with `home` as the login's home.
fn printed_over_a_connection_forwarding(home: &Path, forwarded: &str, command: &str) -> String {
    let output = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("SSH_AUTH_SOCK", forwarded)
        .output()
        .expect("a shell runs on this host");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_forwarded_attach_points_the_sessions_stable_link_at_the_live_socket() {
    // Given a target login, and a connection forwarding the operator's agent
    let home = a_target_home();
    let link = home.path().join(".ssh/tddy-agent-tddy-s1.sock");

    // When the session's tmux command runs over it — here a stand-in printing what the pane
    // would be told
    let printed = printed_over_a_connection_forwarding(
        home.path(),
        "/tmp/ssh-AbC123/agent.4242",
        &with_forwarded_agent_link("tddy-s1", "printf %s \"$SSH_AUTH_SOCK\""),
    );

    // Then the pane is told the session's stable link, and the link leads to the live socket
    assert_eq!(printed, link.to_string_lossy());
    assert_eq!(
        std::fs::read_link(&link).expect("the link exists"),
        PathBuf::from("/tmp/ssh-AbC123/agent.4242")
    );
}

#[test]
fn a_second_forwarded_attach_repoints_the_link_at_the_new_socket() {
    // Given a session whose first connection forwarded one socket and then dropped
    let home = a_target_home();
    let link = home.path().join(".ssh/tddy-agent-tddy-s1.sock");
    let attach = with_forwarded_agent_link("tddy-s1", "true");
    printed_over_a_connection_forwarding(home.path(), "/tmp/ssh-first/agent.1", &attach);

    // When the operator re-attaches over a new connection
    printed_over_a_connection_forwarding(home.path(), "/tmp/ssh-second/agent.2", &attach);

    // Then the running pane's link now leads to the new connection's socket
    assert_eq!(
        std::fs::read_link(&link).expect("the link exists"),
        PathBuf::from("/tmp/ssh-second/agent.2")
    );
}

#[test]
fn each_tmux_session_has_a_forwarded_link_of_its_own() {
    // When
    let first = forwarded_agent_link("tddy-s1");
    let second = forwarded_agent_link("tddy-s2");

    // Then two forwarding sessions on one target never repoint each other
    assert_eq!(first, "\"$HOME/.ssh/tddy-agent-tddy-s1.sock\"");
    assert_eq!(second, "\"$HOME/.ssh/tddy-agent-tddy-s2.sock\"");
}

/// Where `needle` first appears in `fragment`; fails naming it when it is absent.
fn position_of(fragment: &str, needle: &str) -> usize {
    fragment
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} is not in {fragment:?}"))
}

#[test]
fn a_target_session_is_made_with_tddys_options_only_when_none_lives() {
    // When
    let fragment = super::target_tddy_tmux_session_fragment("work", None);

    // Then — nothing is made over a living session; a new one gets the history limit before the
    // window that runs the program exists, and the mouse on
    let guard = position_of(&fragment, "has-session -t '=work'");
    let history = position_of(&fragment, "history-limit 10000");
    let window = position_of(&fragment, "new-window -t '=work:'");
    position_of(&fragment, "mouse on");
    assert!(
        guard < history && history < window,
        "in order: guard, history, window — {fragment:?}"
    );
}

#[test]
fn a_target_session_made_for_an_agent_runs_the_agent_in_its_window() {
    // When
    let fragment = super::target_tddy_tmux_session_fragment("tddy-s1-t1", Some("claude"));

    // Then
    position_of(&fragment, "new-window -t '=tddy-s1-t1:' 'claude'");
}

#[test]
fn a_tmux_tab_on_a_target_makes_its_session_with_tddys_options_before_attaching() {
    // When
    let command = target_tmux_tab_command(Path::new(WORKTREE), "work", None);

    // Then — its session carries the options, and the tab attaches rather than create-or-attach
    position_of(&command, "history-limit 10000");
    position_of(&command, "mouse on");
    position_of(&command, "attach-session -t");
}

#[test]
fn an_agent_tab_on_a_target_makes_its_session_with_tddys_options() {
    // When
    let command = target_agent_tmux_tab_command(Path::new(WORKTREE), "tddy-s1-t1", "claude");

    // Then
    position_of(&command, "history-limit 10000");
    position_of(&command, "mouse on");
}
