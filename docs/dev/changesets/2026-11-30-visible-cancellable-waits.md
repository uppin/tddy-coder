# 2026-11-30 — Pending waits are visible, listable and cancellable

**Type:** Feature

A watch is held by one `WaitSessionWatchEvents` stream at a time (the stream lease in
`session_watches/stream.rs`). A new stream of the same owner used to take the watch over silently,
and the old stream only learned of it on its next call, as an opaque refusal — nobody could see
which waits were open, and orchestrators lost child reports this way.

Now every held stream is a **wait** the daemon records, in memory beside the stream leases (a
daemon restart ends every wait, as it already ends every lease):

- The wait's id is the stream's `stream_id`; it covers the watches its calls name, narrowed by the
  calls' pick, starts at its first call, and is renewed by the same id's next call — keeping its
  start, moving its deadline (the call's `timeout_ms`). A window that passes with nothing to hand
  ends the wait `timed_out`; the answer says so (`stopped`) and the next call re-arms it.
- Takeover is **replace-with-notice**: a newer wait of the same owner that names one of its
  watches ends it `replaced { by_wait_id }`, and both calls' answers carry the notice — the new
  wait's answer names each replaced wait and the watches it took (`replaced`), the old wait's held
  call answers `stopped` instead of the old `Superseded` refusal. The refusal variant is gone, as
  is the "holds none of these watches" wording of `UnknownStream` (reworded to point at starting a
  stream without `stream_id`, or `ListSessionWaits`). No compatibility path: older clients break.
- The agent lists its own waits (`ListSessionWaits`) and stops one (`StopSessionWait` — the held
  call answers `stopped` with cause `stopped_by_agent`). Every answer carries `wait_id` and
  `other_wait_ids`.
- The operator sees a project's waits and cancels one from the web:
  `project.ProjectService.ListPendingWaits` / `CancelPendingWait` (registered in the
  `unbundle_service_split` residual list). A cancel ends the wait `cancelled_by_user`, recording
  the caller's OS user, and the held call returns at once answered `stopped`.
- The registry is general, not orchestrator-specific: any session's stream is a wait (a
  non-orchestrator session's inbox watch flows through the same held-call path). Only where the
  indicator is mounted is orchestrator-only for now.
- The web mounts a `PendingWaitsIndicator` at the top of an orchestrator session's Work queue
  pane, polling the daemon that holds the session and listing that orchestrator's own waits, each
  cancellable.
- `tddy-tools monitor` prints a `stopped` line and exits 0 when its wait is cancelled, stopped or
  replaced; a `timed_out` stop is the stream's heartbeat and is re-armed silently.

Wire names for a cause: `cancelled_by_user`, `stopped_by_agent`, `timed_out`, `replaced`.

Feature documentation: [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md)
(§ Watching sessions). Resolved nothing in `docs/dev/todo/`;
[2026-11-16-session-watches-are-not-shown-on-the-web.md](../todo/2026-11-16-session-watches-are-not-shown-on-the-web.md)
stays open — this shows the waits, not the watches themselves.
