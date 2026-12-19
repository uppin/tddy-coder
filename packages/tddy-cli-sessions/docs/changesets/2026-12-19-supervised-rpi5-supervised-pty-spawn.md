# 2026-12-19 — Supervised cross-user PTY routing and as-user tmux pane env
**Type:** Feature

`CliSessionManager` holds a `SpawnBackendChoice` (wired at daemon startup via `set_spawn_backend`). When supervised and `os_user != daemon_user`, `pty_spawn.rs` spawns through `tddy_spawn::spawn_pty_via_supervisor` and adopts the returned master with `PtyRuntime::adopt_with_exit_hook`; same-user and unsupervised spawns keep the local `portable_pty` path. Tmux `pane_env` files for cross-user sessions go through `write_pane_env_file_via_shell` (`tmux/pane_env.rs`, `tmux/session.rs`): the `0600` file travels over `OsUserShell` stdin so it lands owned by `os_user` with no `libc::chown` and no env value on shell argv.

Covered by `tests/supervised_pane_env.rs`. Scoped suite `./test -p tddy-cli-sessions`: 144 passed, 0 failed. Measurement note: `pty_spawn.rs` grew 540 → 615 production lines; the split stays deferred per [the open record](../code-issues/oversized-file-pty-spawn.md).
