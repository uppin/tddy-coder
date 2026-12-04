# Bounded resources register a named, visible limit; the QueryBranch lane is the first - PRD

**Date**: 2026-12-04
**PRD Type**: Technical Improvement
**Streak**: `#bounds` 1/13 (`feature/bounds/limits`)

## Affected Features

- [docs/ft/daemon/daemon-settings.md](../daemon-settings.md) — `## Prometheus metrics`: new `tddy_limit_*` families
- [docs/ft/coder/pr-stack-live-status.md](../../coder/pr-stack-live-status.md) — the QueryBranch lane's saturation becomes observable

## Summary

A new tiny crate, `tddy-limits`, lets any bounded resource in the daemon — a queue, a worker pool, a
map of pending calls, a breaker — register a **named limit** and report its depth, high-water mark,
rejections and drops. The daemon's `/metrics` endpoint serves every registered limit as
`tddy_limit_{capacity,depth,high_water,rejected_total,dropped_total}{limit=…}`, and the metrics store
(n7) samples the same registry. The crate also carries the shared `Backoff` policy (exponential, capped,
optionally budgeted) that later nodes use instead of their own copies. The QueryBranch blocking lane
(4 permits, 6.2k refusals in the 2026-12-04 Desktop log) is the first adopter.

## Background

The Desktop memory incident (`desktop-memory-log-analysis.md`, 2026-12-04) could not be diagnosed
from metrics: nothing in the daemon reports how full any queue or pool is. Seven separate backoff
implementations exist (`WatchBackoff`, `REOPEN_BACKOFF`, `RejoinBackoff`, `BackoffState`, …) and the
deep crates that own the unbounded structures (`tddy-rpc`, `tddy-livekit`, `tddy-remote-shell`) have
no handle on `DaemonMetrics`. Operator decision 2026-12-04: a tiny registry crate, not threading
`DaemonMetrics` into each crate.

## Proposed Changes

### What's Changing

- `tddy-limits` (new): `LimitRegistry` (a process default plus injectable instances for tests),
  `LimitSpec`, `LimitKind` (`Queue`, `Pool`, `Pending`, `Breaker`), `LimitHandle` (depth set /
  in-out guard, rejected, dropped; dropping the handle deregisters it), `LimitReading`; `Backoff`.
- `tddy-metrics`: `DaemonMetrics` serves the registry's readings as the five `tddy_limit_*` families.
- `tddy-daemon-rpc`: the QueryBranch blocking lane registers `work_queue.query_branch_lane`
  (`Pool`, capacity 4): permits in use as depth, each refusal as a rejection.

### What's Staying the Same

- The lane's size, coalescing and refusal semantics; existing metric families and the `metrics.listen`
  listener; every existing backoff (adopted by later nodes, not here).

## Impact Analysis

### Technical Impact

New crate with std + `parking_lot`-free std sync only; `tddy-metrics` and `tddy-daemon-rpc` gain a
dependency on it. No proto change.

### User Impact

An operator scraping `/metrics` sees the lane's occupancy and refusals; nothing visible in the UI.

## Implementation Plan

One PR: the crate with unit tests, the `/metrics` export, the lane adoption.

## Acceptance Criteria

- [ ] A registered limit is served on `/metrics` with its capacity, depth, high-water, rejected and dropped values.
- [ ] Dropping a limit's handle removes it from the registry and from `/metrics`.
- [ ] Two registries never see each other's limits (tests run in parallel).
- [ ] A refused QueryBranch shows as a rejection on `work_queue.query_branch_lane`, and its depth reads the permits in use.
- [ ] `Backoff` doubles from its initial delay to its cap, resets, and reports exhaustion of an optional budget.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-limits.md` (changeset)
