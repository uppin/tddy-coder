# Changeset: the peer-discovery loop never replays missed ticks or stalls a runtime worker

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — two crates (tddy-daemon-livekit, tddy-session-activity), tokio scheduling semantics (missed-tick behaviour, blocking on a worker), tested with paused time and a current-thread runtime
**Streak**: `#bounds` 4/13 — `feature/bounds/discovery-tick`
**PR**: #1136 — https://github.com/uppin/tddy-coder/pull/1136
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-discovery-tick-initial-discovery.md](./2026-12-04-bounds-discovery-tick-initial-discovery.md) — Exploration 4 § Gap 2 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-livekit-peer-discovery.md` | **⚠ DURING.** The tick construction moves into a helper (so it is testable); no net growth. Shared-file conflict with ~n2~ and n13. |
| `packages/tddy-session-activity/docs/code-issues/complexity-service-stream-acp-replay.md` | **— Unrelated.** |

## Affected Packages

- **tddy-daemon-livekit**: `src/livekit_peer_discovery.rs` (tick, snapshot recording)
- **tddy-session-activity**: `src/codebase_connection.rs` (`CodebaseConnectionWatcher::offer`)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-discovery-tick.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-discovery-tick.md)
- [docs/ft/daemon/livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md)

## Summary

`sync_tick()` builds the 500 ms interval with `MissedTickBehavior::Skip`. `CodebaseConnectionWatcher::offer`
stops holding its caller — the discovery tick, on a runtime worker — until every bus subscriber has
delivered: deliveries go to the watcher's own ordered delivery thread, and the caller waits at most
`CodebaseConnectionWatcher::OFFER_WAIT` (250 ms). Fast subscribers still complete within the call, so the
watcher's synchronous behaviour is unchanged for them; a subscriber delivering over a slow network (the
operator chat channel) no longer stalls the tick.

## Background

Bursts of 100–364 "synced" lines in one second (2026-12-04) = replayed ticks after 50–180 s stalls. The
listener-leak suspicion is refuted (one loop, aborted on reconfigure).

## Responsibility

- `livekit_peer_discovery::sync_tick()` and its use in the discovery loop.
- `CodebaseConnectionWatcher::OFFER_WAIT` and the bounded, ordered `offer` (a delivery thread owned by the watcher).
- ~~The pre-existing unused import in `tddy-session-activity/src/session_deletion.rs` (removed: it failed `-D warnings` for every crate depending on `tddy-session-activity`).~~ Reversed during implementation by orchestrator ruling: the import (`use tddy_fs::Fs as _;`, exactly as on `master`) is used by Linux-only code that macOS clippy cannot see, so it stays; `git diff origin/master -- packages/tddy-session-activity/src/session_deletion.rs` is empty.

## Boundaries

- No change to sync content, `set_metadata` cadence, or registry semantics; no counters (n13).

## Placement

**Streak:** `#bounds` — n4 of 13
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
**Concurrent with:** n1, n2, n3, n5, n6
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Skip missed ticks
- [x] Non-blocking `offer`
- [ ] Snapshot write off the worker — dropped (see Technical Debt & Production Readiness: `record_snapshot` stays on the worker)

## Technical Changes

### State A

- `livekit_peer_discovery.rs:1205-1207` `meta_tick` uses Skip; `:1211` `tick` default Burst; `:1211-1229` the branch awaits `advance_daemon_adv_publish_on_tick` (≤ 5 s); `:485-499` snapshot write on the worker.
- `tddy-session-activity/src/codebase_connection.rs:538-550` `std::thread::scope(...).join()` around a new current-thread runtime, reached from `on_peers`/`settle` each tick.

### State B

- A stall is followed by one sync; an announcement holds the tick for at most `OFFER_WAIT`.

### Delta

- Helper + unit test in `livekit_peer_discovery.rs`; `offer` + `tests/codebase_connection_offer_does_not_block.rs` in tddy-session-activity.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `// TODO(discovery-tick)` bodies; do
not rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`.

1. **`sync_tick`** — `packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs`. Build the interval and
   call `set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip)` before returning it. That is the
   whole change. → `./dev cargo test -p tddy-daemon-livekit --lib sync_tick`
2. **Bounded `offer`** — `packages/tddy-session-activity/src/codebase_connection.rs`.
   - Give `CodebaseConnectionWatcher` a delivery queue: a `std::sync::mpsc::Sender<(SessionNotification,
     std::sync::mpsc::Sender<()>)>` held in the struct (behind a `Mutex` if `Sender` is not `Sync` in
     your toolchain), created in `new`, whose receiver lives on **one** `std::thread` spawned in `new`.
     That thread builds one `tokio` current-thread runtime and loops: receive, `runtime.block_on(
     bus.publish(notification))`, then send `()` on the per-offer done channel. One thread = deliveries
     stay in order. It ends when the sender is dropped (watcher dropped).
   - `offer`: create a done channel, send `(notification, done_tx)` to the queue, then
     `done_rx.recv_timeout(Self::OFFER_WAIT)`. `Ok` → return. `Timeout` → `log::warn!` once per offer
     ("an announcement is still being delivered after 250 ms; the discovery tick goes on") and return.
     `Disconnected` → warn that the delivery thread is gone.
   - Remove the old `std::thread::scope` + per-offer runtime.
   → `./dev cargo test -p tddy-session-activity --test codebase_connection_offer_does_not_block` and the
   regression gate `--test codebase_connection_acceptance` (fast subscribers must still be synchronous).
3. **Gates** — `./test -p tddy-session-activity -p tddy-daemon-livekit`; `./dev cargo clippy --no-deps -p
   tddy-session-activity -p tddy-daemon-livekit --all-targets -- -D warnings`; `./dev cargo fmt`.

Do **not**: move `record_snapshot` off the worker (its doc comment explains why it stays), change the
tick period or what a sync does, or touch the `set_metadata` cadence.

## Implementation Milestones

- [x] `sync_tick` skips missed ticks
- [x] Bounded, ordered `offer`

## Testing Plan

`#[tokio::test(start_paused = true)]` for the tick; a `current_thread` runtime with a concurrent task for
`offer`. No LiveKit.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs` (`sync_tick_tests`, paused time)
- `a_six_second_stall_is_followed_by_one_sync_not_twelve` — ❌ (12 ready today)

**tddy-session-activity** — `packages/tddy-session-activity/tests/codebase_connection_offer_does_not_block.rs`
- `an_announcement_returns_to_the_discovery_tick_while_a_slow_subscriber_is_still_delivering` — ❌
- `an_announcement_held_back_by_a_slow_subscriber_is_still_delivered_once_it_answers` — ❌

Regression gate: `packages/tddy-session-activity/tests/codebase_connection_acceptance.rs` (20 tests,
synchronous delivery for fast subscribers) must stay green.

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) "snapshot write off the worker" dropped — `record_snapshot`'s own doc
  explains it runs only on real transitions and must keep ordering; not a stall source. (2) The stall
  source behind `offer` is the bus awaiting every subscriber in turn, including the network-bound operator
  channel; the fix is a bounded offer (ordered delivery thread + `OFFER_WAIT` 250 ms) rather than an
  async offer, because the watcher's existing tests and callers rely on synchronous delivery for fast
  subscribers. (3) `tokio` dev-dependency gains `test-util` (paused time) in `tddy-daemon-livekit` — a
  feature, not a new crate. (4) Fixed the pre-existing unused import in
  `tddy-session-activity/src/session_deletion.rs` (it failed `-D warnings` for every dependent crate).
- **Shared-file note:** `livekit_peer_discovery.rs` is also edited by n13 (#1145).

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

2026-12-05 — no gaps. Stack gate: standalone (base `master`), leak check clean (`origin/master..HEAD` = this PR's 3 commits only), 1 commit behind `master` with a clean merge probe — no rebase. Responsibility delivered: `sync_tick` skips missed ticks (1/1 paused-time test), bounded ordered `offer` (2/2 does-not-block tests, 20/20 acceptance regression). Boundaries held: no sync-content, `set_metadata`-cadence or registry change. Two recorded deviations from the guide above: (1) `sync_tick` + its tests live in the new `packages/tddy-daemon-livekit/src/sync_tick.rs` (`crate::sync_tick::sync_tick()` at the call site) so `livekit_peer_discovery.rs` does not grow — it is byte-identical to `master` except that one call-site line (2,311 lines both sides); (2) the `session_deletion.rs` import removal was reversed (see Responsibility). Scoped gates: `./test -p tddy-daemon-livekit` 202 passed / 0 failed; `./test -p tddy-session-activity` all suites ok; clippy `--no-deps` clean for `tddy-daemon-livekit`; for `tddy-session-activity` macOS clippy reports only the known Linux-only `tddy_fs::Fs` unused-import (Linux CI is the authority).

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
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
