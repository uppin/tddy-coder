# 2026-12-04 — One circuit breaker per Coder workspace, closed from the workspace's real state

**Category:** Future enhancement (deferred from `#bounds` n9 coder-kinds, #1141)
**Source:** `desktop-memory-log-analysis.md` (2026-12-04): 10.4k `coder ssh` failures against stopped,
signed-out or mismatched workspaces in 51 h, each a fresh process.
**Released by:** `#host-roster` #1122 (Coder host lifecycle) and #1123 (session hosts roster with live
state) merging.

## What `#bounds` n9 does, and what it leaves

n9 classifies a failed `coder ssh` (`UnreachableKind`: workspace stopped / session expired / version
mismatch / transport), backs off the transcript follower, and parks every follower and detach watcher at
its cap on a terminal kind. Each caller still decides alone: ten followers on one stopped workspace each
probe it once per park cap, and none of them learns that the operator has just started it.

## What would close it

- A breaker per workspace (`ShellAddress`), shared by every caller — a `RemoteShell` decorator beside
  `pinned_agent.rs` / `recorded.rs` in `tddy-remote-shell`, held by `TabTargetShell` so the per-probe
  shell resolution in `TargetTmux` shares it. Open on a terminal kind; while open, callers get the last
  `Unreachable` without spawning `coder`.
- Closing it from the workspace's state as the host roster sees it (`CoderWorkspace::is_running()` over
  the HTTP API, `tddy-host-service/src/coder_workspaces.rs:76-86`), and at once when an operator start or
  resume targets the workspace.
- Followers stop (not just park) when the roster reports the workspace stopped, and resume when it runs.

## Why deferred

Operator decision, 2026-12-04: the reset path must follow the workspace's real state, which `#host-roster`
delivers; building a second source of workspace state here would race it.
