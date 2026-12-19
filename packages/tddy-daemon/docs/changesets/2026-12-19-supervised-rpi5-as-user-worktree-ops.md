# 2026-12-19 — Install the spawn backend for as-user worktree ops at startup

**Type:** Feature

`mount_host.rs` installs the daemon's `SpawnBackendChoice` into
`tddy_session_split::service_util` (via the `tddy_session_lifecycle`
re-export) once at startup (`set_spawn_backend`, beside
the `tmux::set_user_runner` and `ssh_agent::set_user_runner` calls), so
supervised cross-user repo-existence checks and worktree cuts route through
`OsUserShell` instead of running git in-process as the daemon user. Three
wiring lines; no behaviour of its own.

Cross-package record: [2026-12-19-supervised-rpi5-as-user-worktree-ops](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-as-user-worktree-ops.md).
Package records: `tddy-git`, `tddy-session-split`, `tddy-spawn`,
`tddy-agent-launch`, `tddy-daemon`.

Covered by the `tddy-git`, `tddy-session-split`, and `tddy-spawn` suites
(scoped local tests green except the one unverified
`remote_managed_worktree_cross_host_acceptance` failure, which CI will judge;
clippy deferred to CI). Open measurement: `mount_host.rs` 536 → 539 production
lines (the 3 wiring lines; record updated, still over budget).
