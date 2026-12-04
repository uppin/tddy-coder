# Orchestrators list and query the daemon's recorded metrics - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#bounds` 13/14 (`feature/bounds/metrics-tools`)

## Affected Features

- [docs/ft/daemon/project-concept.md](../project-concept.md) — the orchestrator tool table gains two tools

## Summary

Two read-only tools are offered to **orchestrator (project-home) sessions only**:

- `ListMetricSeries { from?, to?, prefix? }` — every series recorded in the range (default: last 24 h)
  with its labels, kind (gauge/counter), unit and first/last sample time.
- `QueryMetric { series, labels?, from, to?, step_secs?, aggregate? }` — the points of one series over
  a range; `from`/`to` take RFC 3339 or a relative offset (`-2h`, `-30m`); with `step_secs` the points
  are aggregated per step by `avg` (default), `min`, `max`, `last`, or `rate` (per-second increase, for
  counters).

They read the daemon's metrics store (n8) through the existing `ExecToolService` — no new RPC.

## Background

The operator asked (2026-12-04) for orchestrators to be able to answer "what did memory / queues /
reconnects do in the last hours" without shell access to the host, e.g. while diagnosing the next
memory incident. Decision 2026-12-04: orchestrators only.

## Proposed Changes

### What's Changing

- `tddy-tool-engine`: the two tool definitions, a `MetricsToolPort`, argument parsing and refusals.
- `tddy-daemon-rpc`: the port implemented over the daemon's `MetricsStore`; dispatch.
- `tddy-session-lifecycle` / `tddy-daemon`: the store handle reaches the exec-tool handler.
- The orchestrator prompt and the tool table mention them.

### What's Staying the Same

- Ordinary and conversation-spawner sessions are not offered them. No proto change.

## Impact Analysis

### Technical Impact

Four crates touched for wiring; three hard-coded offered-tool lists updated. Results are capped
(points per answer) so a wide range cannot produce an unbounded answer.

### User Impact

Orchestrators can report trends; nothing in the UI.

## Implementation Plan

One PR: definitions and port, daemon implementation, wiring, lists, docs.

## Acceptance Criteria

- [ ] An orchestrator lists the series recorded in the last hour and sees resident memory among them.
- [ ] An orchestrator queries resident memory over `-1h` with a 5-minute step and gets ≤ 12 aggregated points in time order.
- [ ] `rate` over a counter returns per-second increases; over a gauge it is refused naming the kind.
- [ ] A range whose `from` is after `to`, an unknown series, or an unknown aggregate is refused with a message naming it.
- [ ] An answer is capped at 1,000 points and says it was truncated.
- [ ] An ordinary session is not offered either tool.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-metrics-tools.md` (changeset)
