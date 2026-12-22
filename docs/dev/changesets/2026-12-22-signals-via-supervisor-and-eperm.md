# 2026-12-22 — Route supervised session signals through supervisor/user shell and treat EPERM as alive

**Type:** Fix
**Packages:** `tddy-session-activity`, `tddy-spawn`, `tddy-cli-sessions`, `tddy-agent-launch`

On a supervised host where `tddy-daemon` runs under an unprivileged service account distinct from
the session's OS user:

- `libc::kill(pid, 0)` against another user's live process returns `-1` with `EPERM`, which
  `session_reader::is_pid_alive`, `cli_session_manager/terminals.rs::reap_or_kill`,
  `svc_signal_session.rs::deliver_signal`, and `terminate_task.rs::signal_if_still` previously
  misclassified as "not alive".
- `svc_signal_session.rs`, `terminate_task.rs`, and `tmux_agent_end.rs` sent `SIGINT`/`SIGTERM`/
  `SIGKILL` with in-process `libc::kill`, failing with `EPERM` on supervised user processes.

Changes:
- `tddy-session-activity::session_reader`: added `is_pid_alive_from_kill_result` and exported
  `is_pid_alive`, treating `EPERM` as alive; wired `terminals.rs`, `svc_signal_session.rs`, and
  `terminate_task.rs` to use it.
- `tddy-spawn::supervisor_client`: added `SupervisedSignalOutcome`, `signal_supervised_session`,
  and `stop_supervised_session`.
- `tddy-cli-sessions`: recorded `supervisor_socket: Option<PathBuf>` on `TerminalEntry` /
  `PtyHandle` when spawned via `SpawnPty`.
- `tddy-agent-launch`: added `supervised_signal.rs` and wired `svc_signal_session.rs`,
  `stop_target.rs`, `terminate_task.rs`, and `tmux_agent_end.rs` so supervisor-spawned PTY mains
  signal through `tddy-supervisor` and cross-user tmux pane processes signal through `OsUserShell`.

Details:
[`packages/tddy-agent-launch/docs/changesets/2026-12-22-signals-via-supervisor-and-eperm.md`](../../../packages/tddy-agent-launch/docs/changesets/2026-12-22-signals-via-supervisor-and-eperm.md),
[`packages/tddy-session-activity/docs/changesets/2026-12-22-signals-via-supervisor-and-eperm.md`](../../../packages/tddy-session-activity/docs/changesets/2026-12-22-signals-via-supervisor-and-eperm.md).
