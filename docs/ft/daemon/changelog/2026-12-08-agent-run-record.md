# 2026-12-08 — A session's agent run is recorded durably

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

Every session's directory records its main agent's run in the file `agent-run`: `running` from the
moment its main agent starts or resumes, `ended` (with the time and outcome) once its end is
confirmed. A daemon shutdown does not end a run, so a session that was running when the daemon
stopped still reads as running afterwards. The startup and lazy re-attach skip a session whose run is
recorded ended, or whose close removed its worktree — nothing is probed, and no detach watcher holds
it. A close never hands the client it cancels to a detach watcher, whether or not the target can be
asked. An end confirmed from a `running` record stamps `.session.yaml` `updated_at` with the stop
time, so the drawer's "most recently stopped" order holds
(`2026-11-24-session-stop-time-not-recorded`, resolved here).

- [Session liveness](../session-liveness.md) — [The agent-run record](../session-liveness.md#the-agent-run-record), the restart and closing sections.
- [Session notifications](../session-notifications.md) — the end announcement names its cause.

The first daemon start after the upgrade has no records, and behaves as today: a session with no
`agent-run` file re-attaches exactly as before. Sandboxed and `tool` sessions record no run.
