# Changeset: The RPC participant keeps serving when a peer leaves

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — two crates (tddy-rpc, tddy-livekit); concurrency/ordering semantics (teardown off the loop, reconnect race, abort that cannot land)
**Snapshot mode:** full
**PR:** [#1258](https://github.com/uppin/tddy-coder/pull/1258) · branch `feature/deaf-peer/serve-loop` · base `master`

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
    `log_stall` (the default report). tokio gains the `time` feature in tddy-rpc's normal deps and `test-util` in its dev-deps (no new crate).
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
**Concurrent with:** n1 (#1257), n3, n4
**Blocks:** nothing

    n1 ⇒ n5      (n2, n3, n4: standalone)

## Scope

- [x] Detach on the loop, bounded await off it, stuck forwards named
- [x] Reconnect under the same identity keeps new forwards
- [x] Loop watchdog with backlog, wired into the participant's serve loop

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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

## Red state (contract commit)

Scoped local run, 2026-12-19 (`./dev cargo test -p tddy-rpc --test <file>`), all failing on this node's own `TODO(serve-loop)`:

| Test | Red reason |
|---|---|
| `server_engine_peer_teardown_bound::*` (3) | `ServerEngine::detach_peer` unimplemented |
| `loop_watchdog::*` (3) | `watch_loop` unimplemented |

`cargo clippy -p tddy-rpc --all-targets -- -D warnings` clean; `cargo fmt --all --check` clean. The teardown tests' stuck handler is released when the test's `Release` drops (also on panic) — no leaked threads, no sleeps; watchdog tests run on paused time.

## Green steps

1. `peer_forwards.rs`: store each forward as `(label, JoinHandle)` — `spawn` takes a `label: String` (`"{service}/{method}"`, passed from `spawn_dispatch` / `open_bidi_session`); add `detach(&self, peer) -> Vec<(String, JoinHandle<()>)>` (lock, remove, return). `abort_all` becomes `detach` + finish (or is removed with its last caller); the `Drop` impl in `server_engine.rs` reads the new value shape.
2. `ServerEngine::detach_peer`: retain-out the peer's `active_bidi_sessions` and `pending_multi_message` entries (dropping them closes bidi inputs), then `peer_forwards.detach(peer)` → `PeerTeardown { peer, forwards }`.
3. `PeerTeardown::finish`: abort all, then await them together under one `tokio::time::timeout(within, …)` (e.g. `JoinSet` or awaiting handles while tracking which finished); for each still unfinished, `log::warn!("[rpc] teardown of departed peer {peer} left {label} running after {within:?}: it is inside a call an abort cannot reach")`; return the labels. → teardown tests 1–3 pass.
4. `on_peer_disconnected` = `self.detach_peer(peer).await.finish(PEER_TEARDOWN_BOUND).await` (keeps `server_engine_peer_disconnect.rs` green).
5. `loop_watchdog.rs`: `watch_loop` spawns the pump (reads the source, `delivered += 1`, forwards) and the ticker (`tokio::time::interval(stall_after / 2)` or similar; reports when `busy_since.elapsed() >= stall_after` and that stall not yet reported, `queued_behind = delivered - taken`); `begin` sets `busy_since = Some((Instant::now(), kind))` and `taken += 1`; `BusyGuard::drop` clears it; `log_stall` = `log::warn!`. Use `tokio::time::Instant` so paused time drives it. → watchdog tests 4–6 pass.
6. `tddy-livekit/src/participant/serve.rs`: at the top of `run`, `let (mut events, watchdog) = watch_loop("rpc-serve", std::mem::replace(&mut self.events, …), SERVE_LOOP_STALL_AFTER, log_stall)` (or take `self.events` by restructuring the field into an `Option`), and `let _busy = watchdog.begin(kind)` per event — **`run` must not grow** (code issue `complexity-participant-run.md`); put the event-kind naming in a small helper. `on_participant_disconnected`: `let teardown = self.server.detach_peer(..).await; tokio::spawn(teardown.finish(PEER_TEARDOWN_BOUND));`.
7. Scoped gates: `./test -p tddy-rpc`, `cargo check -p tddy-livekit --all-targets`, clippy both; push and read CI (LiveKit compat suite) for the participant wiring.
8. Wrap: re-measure `run` in its code-issue record (lines/nesting unchanged or better); TODO if `route_bidi_continuation`'s lock-across-send shows up as a second stall path.

## Green state

Scoped local run, 2026-12-19: `./test -p tddy-rpc -p tddy-livekit` — **111 passed, 0 failed, 1 ignored** (the 6 acceptance tests included; `server_engine_peer_disconnect` still green). `./dev cargo clippy -p tddy-rpc -p tddy-livekit --all-targets -- -D warnings` clean; `cargo fmt --all --check` clean. Whole-workspace health and the LiveKit compat suite: CI.

- `peer_forwards.rs`: forwards stored as `(label, JoinHandle)`; `detach` replaces `abort_all` (its last caller is gone).
- `PeerTeardown::finish` awaits each aborted handle in a `JoinSet` waiter task under one `timeout`, so an abort that cannot land never holds it past the bound; dropping the set drops the waiters, not the forwards.
- `loop_watchdog`: pump and ticker hold a `Weak` to the watchdog and end with it.
- `serve.rs`: `run` 120 → 122 lines (+2: the `watch_events` call and the per-event `BusyGuard`), nesting 7 unchanged; the event naming (`event_kind`) and the receiver swap (`watch_events`) are helpers outside `run`. `participant.rs` untouched.
- Seen, not changed (Boundaries): `route_bidi_continuation` holds the `active_bidi_sessions` lock across `input_tx.send().await`; a handler that stops draining a full input channel would hold that lock, and `detach_peer` waits on it.

## Technical debt & production readiness

## Validation results
