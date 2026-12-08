# 2026-12-08 — The lazy re-attach skips a session recorded ended or closed

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

`claude_cli_tmux.rs`: `reattach_when_recorded` reads the session's [agent-run
record](../../../ft/daemon/session-liveness.md#the-agent-run-record) before anything else is probed:
a session recorded `ended` is skipped `AgentEnded` ("its agent is recorded as ended"), one carrying
the `worktree-removed` marker `Closed` ("it was closed"). A session with no record — written by a
daemon that predates the record — re-attaches exactly as before. Full record:
[`docs/dev/changesets/2026-12-08-agent-run-record.md`](../../../dev/changesets/2026-12-08-agent-run-record.md).
