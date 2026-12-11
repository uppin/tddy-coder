# 2026-12-11 — Shutdown ends every agent through termination tasks and waits for them

**Type:** Fix
**PR:** [#1194](https://github.com/uppin/tddy-coder/pull/1194) (`#hard-stop` 3/5)
**Scope:** `tddy-session-lifecycle`, `tddy-agent-launch`, `tddy-desktop`,
`tddy-cli-sessions` (read-only: candidate classification), `tddy-e2e` (install pin)
**Shipped state:** [shutdown termination tasks](../ft/daemon/background-tasks.md#session-stops-run-as-tasks),
[agent-run record](../ft/daemon/session-liveness.md#the-agent-run-record),
[Desktop quit](../../packages/tddy-desktop/docs/quit.md)

A daemon shutdown issues one `terminate_session` task per agent that dies with it —
every held main that is not tmux-run (`PtyMain`), every process tab (`ProcessTab`),
every sandbox runner (`SandboxRunner`) — each with `StopCause::Shutdown` (`#1189`'s
surface, n1), the configured grace and `#1192`'s capture step (n2), and waits for all
of them concurrently before `kill_all` and the jail stops. While any is still running
it logs `shutdown: N termination task(s) still running: <session ids>` every 5 s
(`SHUTDOWN_PROGRESS_INTERVAL`). Selection is a pure function
(`sessions_to_terminate_at_shutdown`: every candidate but tmux-run, first occurrence
wins); `ShutdownTerminations::{tasks, remaining, wait_all}` is what n5's dialog will
drive. `begin_shutdown_terminations` resolves every picked session first, so all graces
run at once; a session that resolves to no target issues no task. `mark_main_stopping`
marks each picked main before anything is signalled, so its exit reads as stopped by
the daemon.

tmux-run agents are never terminated: they outlive the daemon, and the next start
re-attaches them. Bash tabs stay on `kill_all`, as before.

Desktop's quit deadline is `quit_deadline(stop)` = grace + capture budget + 10 s slack
(replacing the fixed 10 s `QUIT_DEADLINE`), read from the hosted daemon's own stop
config. Units and production config cover the worst case: `supervisor.yaml.production`
`shutdown_grace_secs` 20 → 55, the supervisor unit and the per-user and `.deb` units
`TimeoutStopSec` → 70.

No backlog entries resolved: both `## Prerequisites` entries stay ⚠ DURING (restart
policy and crash-detector half of the orphans record, unrelated; supervisor grace, now
raised). Code issues: `oversized-file-terminate-task.md` re-measured 592 → 595 (+3 for
the `Shutdown` variant this PR owns), split still deferred — n1 owns the task and the
stack is open.

Validation (2026-12-11, scoped, macOS): `cargo fmt --check` clean; scoped clippy
`-D warnings -A unused-imports` clean (the single allow is master's pre-existing
unused import in untouched `tddy-session-activity`); `shutdown_terminations` 5/5,
`svc_shutdown_terminations` 1/1, `bounded_shutdown` 3/3, `terminate_task` 3/3,
`install_supervisor` 37/37, tmux survival pin 1/1.
