# 2026-12-22 — Treat EPERM from kill(pid, 0) as alive

- Exported `session_reader::is_pid_alive` and `is_pid_alive_from_kill_result`, returning `true`
  when `kill(pid, 0)` returns `0` or fails with `EPERM`.
- Added unit test `is_pid_alive_treats_eperm_as_alive_and_esrch_as_dead`.
