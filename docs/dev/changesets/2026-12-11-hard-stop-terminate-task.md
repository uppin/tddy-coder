# 2026-12-11 — A session stop SIGKILLs an agent that ignores SIGTERM, as a termination task

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)
**Scope:** `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-kernel`,
`tddy-daemon-rpc`, `tddy-cli-sessions`, `tddy-service`, `tddy-session-web`,
`tddy-tool-engine` (plus generated `session_pb` in `tddy-client-web` /
`tddy-rust-typescript-tests`)

Every per-session stop runs as a kept tddy task of kind `terminate_session`: SIGTERM
the agent's stop target, wait `session_stop.grace_secs` (default 30, daemon YAML),
SIGKILL the pid — and its process group when the agent leads one — once the grace runs
out. Each stop target is identified by pid and start time, so a reissued pid is never
signalled. The stop answers only once the agent is gone, with the task id and how it
ended (`EXITED_ON_SIGTERM`, `KILLED_AFTER_GRACE`, `KILLED_ON_CANCEL`, `ALREADY_GONE`).
Cancelling the task kills at once. Terminate, `SignalSession` SIGTERM/SIGKILL, the
`TerminateSession` tool, Close, Delete, project delete and local tmux-run ends all go
through it. The web Terminate button holds a Terminating… pending state until the stop
answers. A stop forwarded to another daemon waits the grace plus slack.

Resolved backlog: `docs/dev/todo/2026-11-22-coder-target-stop-reads-exit-code-1.md`
(deleted at wrap) — a direct coder/ssh main the daemon is stopping is classified as
stopped, whatever its exit status. Added for later:
`docs/dev/todo/2026-12-09-supervisor-brokered-agents-are-not-captured-before-the-kill.md`
(capture of supervisor-brokered children, for `#hard-stop` 2/5) and
`docs/dev/todo/2026-12-11-hard-stop-oversized-files-deferred-to-post-stack.md`
(post-stack splits for the files the file-length gate flagged: `svc_signal_delete_session.rs`
541 → 680, `test_util.rs` 531 → 544, `pty_spawn.rs` 530 → 540, `SessionMainPane.tsx`
510 → 512, `SessionsDrawerScreen.tsx` 592 → 593; generated `session_pb.ts` excluded).

Validation (2026-12-11, scoped): `cargo fmt` clean; `cargo clippy` clean for touched code
(single pre-existing master failure in untouched `tddy-session-activity`); `tddy-agent-launch`,
`tddy-daemon-kernel`, `tddy-cli-sessions`, `tddy-service`, `tddy-tool-engine` package runs green;
`terminate_session_acceptance` 9/9; `close_session` 66/66, `delete_session_escalation` 2/2,
`signal_session` 3/3, `session_liveness_acceptance` 10/10, `tool_session_liveness_acceptance` 6/6;
`SessionTerminatePending.cy.tsx` 1/1. Unrelated remote/sandbox suites fail on the host's
missing ssh-agent key for buildbox — environmental, untouched by this change.

Shipped state: [Long-running background tasks](../ft/daemon/background-tasks.md#session-stops-run-as-tasks),
[session-liveness](../ft/daemon/session-liveness.md#what-acts-on-held-processes).
