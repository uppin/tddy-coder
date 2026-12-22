# 2026-12-22 — Route supervised PTY and tmux pane signals through supervisor / OsUserShell

- Added `supervised_signal.rs` (`SupervisedSignalClient`, `deliver_supervised_signal_with`,
  `deliver_supervised_signal`, `kill_supervised_pid`, `signal_user_process_via_shell`,
  `signal_user_process_if_still_via_shell`, `signal_user_process`, `signal_user_process_if_still`).
- Added `ProcessRole::SupervisedPtyMain { socket_path }` in `stop_target.rs` populated from
  `PtyHandle::supervisor_socket`.
- Wired `svc_signal_session.rs`, `terminate_task.rs`, and `tmux_agent_end.rs` to route supervised
  PTY signals through `tddy-supervisor` and cross-user tmux pane signals through `OsUserShell`,
  using `is_pid_alive` (`EPERM` = alive) for liveness checks.
- Added 5 acceptance tests in `tests/supervised_signals.rs`.
