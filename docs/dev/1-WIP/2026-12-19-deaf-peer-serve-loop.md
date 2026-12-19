# Changeset: The RPC participant keeps serving when a peer leaves

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — two crates (tddy-rpc, tddy-livekit); concurrency/ordering semantics (teardown off the loop, reconnect race, abort that cannot land)
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-19-deaf-peer-serve-loop-initial-discovery.md`](./2026-12-19-deaf-peer-serve-loop-initial-discovery.md).

## Prerequisites

- [`packages/tddy-livekit/docs/code-issues/complexity-participant-run.md`](../../packages/tddy-livekit/docs/code-issues/complexity-participant-run.md) — **during, not claimed**: `run` (120 lines, nesting 7) must not grow. The watchdog's event pump and guard live in `tddy-rpc::loop_watchdog`; `run` gains at most the pump call and one guard line, and the disconnect arm's body moves into `on_participant_disconnected` (already extracted).
- `packages/tddy-livekit/src/participant.rs` is 499 lines — untouched.
- [2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md](../todo/2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md) — **during**: every new test is in-memory (`ServerEngine` over channels, paused time); none uses LiveKit.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-serve-loop.md`](../../ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-serve-loop.md)

## Responsibility

- `tddy-rpc`:
  - `ServerEngine::detach_peer(&self, peer) -> PeerTeardown` — removes the peer's bidi sessions,
    pending multi-message calls and forward handles; returns the handles.
  - `PeerTeardown::finish(self, within: Duration) -> Vec<String>` — aborts, awaits each within the
    bound, warns naming every forward still running, returns their labels.
  - `PEER_TEARDOWN_BOUND` (5 s); `on_peer_disconnected` = `detach_peer` + `finish(PEER_TEARDOWN_BOUND)`.
  - `PeerForwards` registers each forward with its `service/method` label.
  - New module `loop_watchdog`: `watch_loop(name, events, stall_after, report) -> (events, Arc<LoopWatchdog>)`
    (a counting pump: delivered vs processed), `LoopWatchdog::begin(event_kind) -> BusyGuard`,
    `LoopStall { loop_name, event_kind, busy_for, queued_behind }`, `SERVE_LOOP_STALL_AFTER` (10 s),
    `log_stall` (the default report). tokio gains the `time` feature in tddy-rpc's normal deps (no new crate).
- `tddy-livekit` (`participant/serve.rs`): `run` reads events through `watch_loop` and holds a
  `BusyGuard` per event; `on_participant_disconnected` calls `detach_peer` on the loop and spawns
  `finish(PEER_TEARDOWN_BOUND)`.

## Boundaries

- Does not bound bidi-continuation routing (`route_bidi_continuation` holds the sessions lock across `send().await`) — recorded as a TODO if it shows up in green.
- Does not change *why* a forward can get stuck — the blocking git call is n1's.
- No LiveKit test; the serve-loop wiring is covered by the existing compat suite on CI.

## Placement

**Streak:** `#deaf-peer` — n2 of 5
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it (its tests simulate the stuck forward with a handler blocked on a std channel)

## Dependencies

None — this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR publishes `detach_peer`, `PeerTeardown::finish`, `PEER_TEARDOWN_BOUND`,
the `loop_watchdog` module's types and functions (bodies `TODO(serve-loop)`), and the failing tests below.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test drives `ServerEngine` / `LoopWatchdog` in memory
**Concurrent with:** n1, n3, n4
**Blocks:** nothing

    n1 ⇒ n5      (n2, n3, n4: standalone)

## Scope

- [ ] Detach on the loop, bounded await off it, stuck forwards named
- [ ] Reconnect under the same identity keeps new forwards
- [ ] Loop watchdog with backlog, wired into the participant's serve loop

## Technical changes

### State A

`run` → `on_participant_disconnected` → `on_peer_disconnected().await` → `abort_all` awaits each
handle unbounded. No stall detection.

### State B

Loop: `detach_peer().await` (lock-and-remove only) → `tokio::spawn(teardown.finish(PEER_TEARDOWN_BOUND))`.
Events pass a counting pump; a ticker warns on a held event.

### Delta

| Package | Change |
|---|---|
| tddy-rpc | `server_engine.rs` (detach/finish), `peer_forwards.rs` (labels, detach), new `loop_watchdog.rs` |
| tddy-livekit | `participant/serve.rs` wiring (net ≤ +3 lines in `run`) |

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_departed_peers_forward_that_ignores_its_abort_does_not_hold_teardown_past_the_bound` | `packages/tddy-rpc/tests/server_engine_peer_teardown_bound.rs` | bound + names the stuck forward |
| `the_engine_answers_the_next_call_while_a_departed_peers_forward_is_still_stuck` | same | serving continues |
| `a_peer_that_reconnects_keeps_the_forwards_it_opened_after_it_was_detached` | same | reconnect race |
| `an_event_held_past_the_stall_threshold_is_reported_with_its_kind_and_backlog` | `packages/tddy-rpc/tests/loop_watchdog.rs` | watchdog report |
| `a_loop_that_finishes_each_event_promptly_reports_nothing` | same | no false alarm |
| `a_quiet_loop_with_nothing_to_do_reports_nothing` | same | no false alarm on an idle room |

## TODO

- [x] Record initial discovery (`2026-12-19-deaf-peer-serve-loop-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Decisions & trade-offs

- **Detach on the loop, await off it** (operator 2026-12-19) — reconnect-safe; spawning the whole teardown would let a late teardown abort a reconnected peer's new forwards.
- **Watchdog = held event with backlog** (operator 2026-12-19) — silence alone false-alarms on a quiet room. Backlog needs a counting pump because the loop owns LiveKit's receiver.
- A stuck forward is **leaked with a warning**, not waited on: a tokio abort cannot land in a blocking syscall, and waiting is exactly the defect.

## Technical debt & production readiness

## Validation results
