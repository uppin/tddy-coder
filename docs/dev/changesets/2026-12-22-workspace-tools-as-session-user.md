# 2026-12-22 — Unsandboxed workspace tools run as the session's OS user on supervised hosts

**Type:** Fix
**Packages:** `tddy-session-lifecycle`, `tddy-tool-engine`, `tddy-session-agents`, `tddy-daemon-rpc`

On a supervised host, `tddy-daemon` runs under an unprivileged service account distinct from the
session's OS user. Previously, `LocalExecTools::route_tool` dispatched unsandboxed workspace tool
calls (`Shell`, `Read`, `Write`, `StrReplace`, `Delete`, `Grep`, `Glob`) through `LocalShell`,
executing them inside the daemon process as the service account rather than as the session's user.

`LocalExecTools` now takes a `UserToolShells` port backed by `BackendUserToolShells`: on a
supervised host where the session's OS user differs from the daemon's own account, host-worktree
tools route through `RemoteShell::over(OsUserShell, worktree_root)`. Empty or unresolvable OS users
under a supervisor fail closed instead of falling back to in-process execution. `tddy-tool-engine`'s
`RemoteShell` was split into `shell/remote_tools.rs` (reducing `shell.rs` from 509 to 300
production lines) and hardened so non-zero helper exits fail `Read`/`Write`/`Delete`, `Read` honors
`offset`/`limit` windowing, `StrReplace` enforces unique matches, and negative exit statuses stay
non-zero.

Details:
[`packages/tddy-session-lifecycle/docs/changesets/2026-12-22-workspace-tools-as-session-user.md`](../../../packages/tddy-session-lifecycle/docs/changesets/2026-12-22-workspace-tools-as-session-user.md),
[`packages/tddy-tool-engine/docs/changesets/2026-12-22-workspace-tools-as-session-user.md`](../../../packages/tddy-tool-engine/docs/changesets/2026-12-22-workspace-tools-as-session-user.md).
