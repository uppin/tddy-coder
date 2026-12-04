# Changeset: the peer-discovery loop never replays missed ticks or stalls a runtime worker

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — two crates (tddy-daemon-livekit, tddy-session-activity), tokio scheduling semantics (missed-tick behaviour, blocking on a worker), tested with paused time and a current-thread runtime
**Streak**: `#bounds` 5/14 — `feature/bounds/discovery-tick`

## Initial Discovery

[2026-12-04-bounds-discovery-tick-initial-discovery.md](./2026-12-04-bounds-discovery-tick-initial-discovery.md) — Exploration 4 § Gap 2 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-livekit-peer-discovery.md` | **⚠ DURING.** The tick construction moves into a helper (so it is testable); no net growth. Shared-file conflict with n2 and n14. |
| `packages/tddy-session-activity/docs/code-issues/complexity-service-stream-acp-replay.md` | **— Unrelated.** |

## Affected Packages

- **tddy-daemon-livekit**: `src/livekit_peer_discovery.rs` (tick, snapshot recording)
- **tddy-session-activity**: `src/codebase_connection.rs` (`CodebaseConnectionWatcher::offer`)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-discovery-tick.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-discovery-tick.md)
- [docs/ft/daemon/livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md)

## Summary

`sync_tick()` builds the 500 ms interval with `MissedTickBehavior::Skip`. `CodebaseConnectionWatcher::offer`
stops joining a scoped thread that runs a fresh current-thread runtime on the caller's worker — it becomes
async (or hands work to `spawn_blocking`), so the discovery task's worker is never parked. Recording the
host-registry snapshot (file write + fsync) moves to the blocking pool.

## Background

Bursts of 100–364 "synced" lines in one second (2026-12-04) = replayed ticks after 50–180 s stalls. The
listener-leak suspicion is refuted (one loop, aborted on reconfigure).

## Responsibility

- `sync_tick()` and its use; the async (non-blocking) `offer`; snapshot recording on the blocking pool.

## Boundaries

- No change to sync content, `set_metadata` cadence, or registry semantics; no counters (n14).

## Placement

**Streak:** `#bounds` — n5 of 14
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it.

## Dependencies

None — standalone. Nothing in this PR is another node's surface.

## Draft PR contract

First push: `sync_tick()` returning today's Burst interval and `offer`'s new signature over the old body
(`// TODO(discovery-tick): implement`), plus the failing tests.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — paused-time and current-thread-runtime tests of its own functions.
**Concurrent with:** n1, n2, n3, n4, n6, n7
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Skip missed ticks
- [ ] Non-blocking `offer`
- [ ] Snapshot write off the worker

## Technical Changes

### State A

- `livekit_peer_discovery.rs:1205-1207` `meta_tick` uses Skip; `:1211` `tick` default Burst; `:1211-1229` the branch awaits `advance_daemon_adv_publish_on_tick` (≤ 5 s); `:485-499` snapshot write on the worker.
- `tddy-session-activity/src/codebase_connection.rs:538-550` `std::thread::scope(...).join()` around a new current-thread runtime, reached from `on_peers`/`settle` each tick.

### State B

- A stall is followed by one sync; no worker blocks inside the tick.

### Delta

- Helper + unit test in `livekit_peer_discovery.rs`; `offer` + `tests/codebase_connection_offer_does_not_block.rs` in tddy-session-activity.

## Implementation Milestones

- [ ] Tick helper
- [ ] Async offer
- [ ] Snapshot write

## Testing Plan

`#[tokio::test(start_paused = true)]` for the tick; a `current_thread` runtime with a concurrent task for
`offer`. No LiveKit.

## Acceptance Tests

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs` (unit)
- `a_six_second_stall_is_followed_by_one_sync_not_twelve`

**tddy-session-activity** — `packages/tddy-session-activity/tests/codebase_connection_offer_does_not_block.rs`
- `offering_peers_on_a_current_thread_runtime_lets_another_task_progress`
- `an_offered_peer_set_is_still_settled_into_connection_events`

## Technical Debt & Production Readiness

_(populated during development)_

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

_(not run)_

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Skip, not Delay** — a late sync should happen once now; the next tick realigns to the period.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-discovery-tick-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-daemon-livekit`, `./test -p tddy-session-activity`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-daemon-livekit -- -D warnings`, `cargo clippy -p tddy-session-activity -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
