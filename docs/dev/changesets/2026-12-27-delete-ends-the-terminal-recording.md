# 2026-12-27 — A deleted session's directory stays deleted

**Problem.** The daemon records an agent's terminal in its session's directory (`terminals/main.capture`):
periodically while it runs, and once more when it exits. Each write creates the directory when it is missing.
Deleting a session stopped the agent and removed the directory without waiting for the exit write, so a late write
either made the removal fail ("failed to remove session directory") or brought the directory of a deleted session
back. Deleting a jailed session from Telegram had it too: that path stopped the jail but left it registered, so its
recorder wrote once more.

**Fix.**

- `CliSessionManager::stop_session_for_delete` stops the session and closes its recording without writing it, after
  waiting for a write already under way. `DeleteSession` and both `HeldSessions` implementations (Telegram's delete)
  use it. A stop or a close still records the terminal's last output.
- A recording stays registered until its exit write is done (`finish_main_recording`, and `JailRecorder::finish` for
  a jail). It used to be unregistered first, which left a delete nothing to wait for.
- `DaemonTerminalSessionStore`'s `HeldSessions::stop_session` removes the jail from its registry, as `DeleteSession`
  does, and that ends the jail's recording.

**Tests.** `a_session_stopped_for_its_delete_does_not_write_its_directory_back` (`tddy-cli-sessions`,
`tests/capture_recorder.rs`) and `a_jailed_session_stopped_for_its_delete_does_not_write_its_directory_back`
(`tddy-session-lifecycle`, `tests/deleted_jail_recording.rs`); both failed before the fix. The wait for a write
already under way is tested in `capture_recorder_tests.rs`.
