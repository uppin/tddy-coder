# Changeset: pending waits are visible, listable and cancellable

**Date**: 2026-11-30
**Status**: 🚧 In Progress (planned; failing tests written)
**Type**: Feature

## Affected Packages

`tddy-session-activity`, `tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-service` (proto),
`tddy-workqueue-web`, `tddy-session-web`

## Related Feature Documentation

- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) — § Watching sessions,
  `WaitSessionWatchEvents`
- [docs/dev/todo/2026-11-16-session-watches-are-not-shown-on-the-web.md](../todo/2026-11-16-session-watches-are-not-shown-on-the-web.md)

## Summary

A watch is held by one `WaitSessionWatchEvents` stream at a time (the stream lease in
`session_watches/stream.rs`). A new stream of the same owner takes the watch over **silently**,
and the old stream only learns of it on its next call, as an opaque refusal ("taken over by another
monitor" / "stream … holds none of these watches"). Nobody can see which waits are open: not the
agent, not the operator. Orchestrators lost child reports this way.

This change makes every open wait a recorded, listable, stoppable thing, with a cause on every end.

## Decisions (open questions settled)

| Question | Decision | Why |
|---|---|---|
| Batch semantics | **Explicit wait ids = the existing `stream_id`.** One call already takes several `watch_ids` and a `session_ids`/`kinds` pick, so a single wait can cover everything; no new "one stream per session" rule. | No new concept; `tddy-tools monitor --watch` resume keeps working. |
| Takeover | **Replace with notice.** The new wait's answer names each replaced wait and the watches taken (`replaced`); the old wait ends with cause `replaced { by_wait_id }`, which its held call / next call answers instead of the opaque refusal. | Refusing would break monitor resume (`--watch`); merging two streams' ack positions is unsound. |
| Registry location | **Per daemon, in memory**, beside the stream leases in `SessionWatchStore`. A daemon restart ends every wait (as it already ends every lease). | Waits are no more durable than the leases they describe. |
| Cross-host wait | Listed on the **watcher's** daemon (the one the orchestrator calls). The web indicator reads the daemon holding the orchestrator session. | The wait and its lease live there; the watched host only forwards events. |
| How a cancel reaches the agent | The held `WaitSessionWatchEvents` call **returns at once** with `stopped: { wait_id, cause }`; no new notification-log record or watch kind. | Avoids touching `WatchKind` / `matcher.rs` / `session_notification.rs`, which #1085 and #1089 both edit. |

**Stacking:** not stacked on #1085 or #1089. This change adds no watch kind and no log record kind,
so it shares no edited symbols with them; it is an independent PR off `master`.

## Scope

- [x] Create changeset
- [x] Failing tests (store, tool engine, web component)
- [ ] `tddy-session-activity`: `session_watches/waits.rs` registry — `register_wait`,
      `pending_waits_of`, `pending_waits_in_project`, `stop_own_wait`, `cancel_wait`,
      `wait_stop_cause`, `watch_wait_stop`.
- [ ] `tddy-daemon-rpc` `exec_tool/project_home_watch_stream.rs`: register the wait on each call
      (deadline = call's `timeout_ms`), select on `watch_wait_stop` while holding, and add
      `wait_id`, `other_wait_ids`, `replaced`, `stopped` to the answer. A timeout answers
      `stopped.cause = "timed_out"`.
- [ ] `tddy-tool-engine`: `ListSessionWaits`, `StopSessionWait` defined, routed, argument-checked;
      port methods `list_waits` / `stop_wait` (stubs exist).
- [ ] Proto + daemon RPC for the operator: `ListPendingWaits(project_id)` and
      `CancelPendingWait(project_id, wait_id)` (cancel records the caller's OS user).
- [ ] Web: `PendingWaitsIndicator` (`tddy-workqueue-web`, stub exists) at the top of the Work queue
      pane, fed by the RPC in `SessionWorkQueueTab`.
- [ ] Docs: `project-concept.md` tool table rows for the two new tools and the new answer fields.

## Technical Changes

**State A**: `StreamLeases` maps watch → lease (owner, stream_id, until). Takeover drops the old
lease; the old stream is refused later as `StreamRefusal::Superseded` / `UnknownStream`.

**State B**: a `waits` map beside the leases: wait_id → `PendingWait { owner, scope, started,
deadline }` plus a `tokio::sync::watch` stop channel. Ended waits keep their `WaitStopCause` for one
lease grace so the late call of a replaced or cancelled stream answers the cause.

Cause wire names: `cancelled_by_user`, `stopped_by_agent`, `timed_out`, `replaced`.

## Acceptance Tests

- `packages/tddy-session-activity/tests/session_waits_unit.rs` — 9 tests: listing with scope/start/
  deadline; a next call keeps its start; operator sees all waits in the project; other wait ids on
  register; replace-with-notice; operator cancel → `CancelledByUser` reaches the held call; agent
  stop; deadline → `TimedOut`; cannot stop another orchestrator's wait.
- `packages/tddy-tool-engine/tests/project_home_watch_stream_tools.rs` — 4 new tests: tools defined
  and routed; list passes the daemon's answer; stop passes the id and answers cause + other ids;
  stop without `wait_id` is refused naming `ListSessionWaits`.
- `packages/tddy-workqueue-web/cypress/component/PendingWaitsIndicatorAcceptance.cy.tsx` — 4 tests:
  count; dropdown lists what and since when; cancel calls back with that wait; zero state.

Not yet covered by a red test (to add at green, with the wiring): the daemon held call returning on
cancel, and the `SessionWorkQueueTab` mounting the indicator over an in-memory RPC backend.

## Prerequisites (Step 2b cross-check)

| Record | Verdict |
|---|---|
| [2026-11-16-session-watches-are-not-shown-on-the-web.md](../todo/2026-11-16-session-watches-are-not-shown-on-the-web.md) | ℹ partly answered — this shows waits, not watches; leave open |
| [2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md](../todo/2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md) | — unrelated (follow routing, not wait registry) |
| `packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-stream-execute-tool.md` | ⚠ during — green touches the stream executor; do not grow it, add the wait handling in its own function |

## Open questions left for the developer

- Should a replaced wait's late call keep the old `Superseded` refusal text for compatibility with
  existing `tddy-tools monitor` builds, or answer `stopped` only? (Plan: answer `stopped`; the monitor
  is updated in the same PR.)
- Indicator scope: per orchestrator session (the inspected one) — chosen — vs. whole project.
