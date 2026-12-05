# Changeset: an abandoned RPC call or a closed connection releases everything it held

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one crate, but cancellation/drop semantics in the engine every RPC client and server shares (concurrency and ordering)
**Streak**: `#bounds` 8/13 — `feature/bounds/rpc-release`
**PR**: #1140 — https://github.com/uppin/tddy-coder/pull/1140
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-rpc-release-initial-discovery.md](./2026-12-04-bounds-rpc-release-initial-discovery.md) — Exploration 4 § Gap 1 (the `tddy-rpc` rows of the buffer table) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-07-rpc-dropped-call-leaves-pending-entry.md](../todo/2026-11-07-rpc-dropped-call-leaves-pending-entry.md) | **⚠ DURING → narrowed here.** The drop guard (first bullet of *What a fix needs*) is this node's. The second bullet — what the daemon does about a request the remote already acted on (idempotency / reconcile) — stays open; wrap narrows the entry to it, never deletes it. |

## Affected Packages

- **tddy-rpc**: `src/client_engine.rs` (drop guards), `src/server_engine.rs` (abort on drop), limits registration

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-rpc-release.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-rpc-release.md)
- [docs/ft/coder/rpc-multi-transport.md](../../ft/coder/rpc-multi-transport.md)

## Summary

`ClientEngine` removes a call's pending entry when the call's future (unary) or receiver (server stream) is
dropped. `ServerEngine` aborts every request task it spawned when it is dropped — which is what happens
when the connection it served ends. Pending calls and in-flight requests are `tddy-limits` limits.

## Background

`pending_unary` / `pending_streams` (`client_engine.rs:24-25,105-145`) lose an entry only on a reply; a
timed-out peer forward (`tddy-daemon-kernel/src/peer_forwarding.rs:183-188`) leaves one per call for the
life of the shared factory engine. `PeerForwards.by_peer` (`server_engine.rs:47,57-71`) is pruned on
completion or on a *remote* peer's disconnect, but nothing aborts it when *our* connection ends: streaming
forwards keep running, parked on an outgoing channel whose drain retries 30 × 500 ms per frame.

## Responsibility

- `ClientEngine::{pending_calls, with_limits}`, `client_engine::PENDING_LIMIT`; pruning of entries whose receiver is gone (`Sender::is_closed`) on every `register_*` and `pending_calls` — **no signature change** for any caller (pass-2 revision, approved).
- `impl Drop for ServerEngine` aborting every `PeerForwards` handle; `ServerEngine::with_limits`, `server_engine::IN_FLIGHT_LIMIT`.
- Limits `rpc.client.pending` and `rpc.server.in_flight` (`Pending`): by default one process-wide handle each, so the depth aggregates over every engine; `with_limits` gives an engine its own registry (tests).

## Boundaries

- No change to what the daemon does about an already-acted-on request (TODO second bullet).
- No change to `tddy-livekit`'s publisher (n10) or the outgoing queue size.

## Placement

**Streak:** `#bounds` — n8 of 13
**Unit:** stack `limits` — position 3 of 8 (n1 · n7 · **n8** · n9 · n10 · n11 · n12 · n13)
**Base:** `feature/bounds/metrics-store` (n7)
**Why stacked:** its limit assertions read n1's registry. Above n7 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` (#1131) limits | `LimitRegistry`, `LimitHandle`, `InFlight` | each engine registers its two limits; tests read the readings | change the registry or its kinds |

## Draft PR contract

First push: the engines' constructors accept a `LimitRegistry` (defaulting to `process()`), the limit
fields, an empty `Drop for ServerEngine` and a guard type with `// TODO(rpc-release): implement`, plus
the failing tests. Builds clean.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (limit assertions); the release behaviour itself needs nothing else.
**Concurrent with:** n7, n9, n10, n11
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Client drop guards
- [x] Server abort on drop
- [x] Limits
- [ ] TODO 2026-11-07 narrowed (at wrap)

## Technical Changes

### State A

- `client_engine.rs:24-25` `pending_unary`, `pending_streams`; inserted `:105-145`; removed only on a response (`:278`, `:294`).
- `server_engine.rs:47,57-71` `PeerForwards.by_peer`; `spawn_dispatch` spawns per request (`:317-343`); prune on completion (`:75-84`) and on `ParticipantDisconnected` (`:88-97`, `:229-243`); no `Drop`.
- Existing tests: `packages/tddy-rpc/tests/{client_engine,client_engine_stale_correlation,server_engine,server_engine_peer_disconnect,...}.rs`.

### State B

- Dropping a call future or stream receiver removes its entry synchronously (guard `Drop`); a late reply finds no entry and is discarded (as today for unknown ids).
- Dropping a `ServerEngine` aborts every forward; `PeerForwards` is empty.
- `rpc.client.pending` and `rpc.server.in_flight` read the map sizes.

### Delta

- `client_engine.rs`: guard type held by the call future / stream receiver.
- `server_engine.rs`: `Drop` aborting forwards; in-flight guard per spawned request.
- New tests `tests/client_engine_dropped_call.rs`, `tests/server_engine_connection_end.rs`.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(rpc-release)` bodies; do not
rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`.

1. **Count pending calls** — `packages/tddy-rpc/src/client_engine.rs`. In both `register_unary` and
   `register_stream`, set the new entry's `_in_flight: Some(self.pending_limit.enter())` (replace the two
   `None // TODO`). The guard leaves the limit when the entry is removed from its map — by a reply, by
   pruning, or when the engine is dropped.
2. **Prune abandoned entries** — add a private `fn prune_abandoned(&self)` that does
   `pending_unary.retain(|_, p| !p.sender.is_closed())` and the same for `pending_streams`
   (`tokio::sync::oneshot::Sender::is_closed` / `mpsc::Sender::is_closed` are true once the caller dropped
   its receiver). Call it at the start of `register_unary`, `register_stream` and `pending_calls`; then
   make `pending_calls` return the two lengths summed (as it does now). Nothing else changes: a late reply
   already finds no entry and is dropped by `on_response`.
   → `./dev cargo test -p tddy-rpc --test client_engine_dropped_call`
3. **Count in-flight server requests** — `packages/tddy-rpc/src/server_engine.rs`. Where a request's
   forward is spawned (`PeerForwards::spawn`, called from `spawn_dispatch`), take
   `let in_flight = self.in_flight_limit.enter();` and move it into the spawned future so it drops when
   the forward ends or is aborted. Remove the `TODO` in `with_limits`.
4. **Abort on drop** — `impl Drop for ServerEngine`: `if let Ok(mut by_peer) =
   self.peer_forwards.by_peer.try_lock() { for handle in by_peer.drain().flat_map(|(_, f)| f.into_values())
   { handle.abort(); } }`. When `try_lock` fails (a forward is mid-`forget`), spawn nothing and log at
   `debug` — the only holder is a forward deregistering itself. No `.await` in `Drop`.
   → `./dev cargo test -p tddy-rpc --test server_engine_connection_end`
5. **Gates** — `./test -p tddy-rpc` (the existing `server_engine_peer_disconnect.rs`,
   `client_engine*.rs` suites must stay green); `./dev cargo clippy --no-deps -p tddy-rpc --all-targets --
   -D warnings`; `./dev cargo fmt`. Every RPC client and server in the workspace uses these engines —
   also run `./test -p tddy-livekit` as a smoke check.

Do **not**: change `register_*`/`begin_*` signatures, the wire envelope, deadlines, or the 256-frame
outgoing queue (`tddy-livekit`, n10 #1142). The idempotency half of
`docs/dev/todo/2026-11-07-rpc-dropped-call-leaves-pending-entry.md` stays open — narrow the entry at wrap.

## Implementation Milestones

- [x] Unary drop guard
- [x] Stream drop guard
- [x] Server abort on drop
- [x] Limits

## Testing Plan

Integration tests in `tddy-rpc/tests/` over the in-memory envelope transports the existing engine tests
use (confirm the helper in pass 2). Ordering assertions use explicit synchronisation, no sleeps.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-rpc** — `packages/tddy-rpc/tests/client_engine_dropped_call.rs`
- `a_unary_call_dropped_before_its_reply_leaves_no_pending_entry` — ✅
- `a_server_stream_whose_receiver_is_dropped_leaves_no_pending_entry` — ✅
- `a_reply_arriving_after_its_call_was_dropped_is_ignored_and_forgets_nothing_else` — ✅ regression guard
- `pending_calls_read_on_the_client_pending_limit` — ✅

**tddy-rpc** — `packages/tddy-rpc/tests/server_engine_connection_end.rs`
- `dropping_the_server_engine_aborts_its_in_flight_streams` — ✅
- `in_flight_requests_read_on_the_server_limit_and_return_to_zero` — ✅

## Technical Debt & Production Readiness

- **Link revision (6h):** no drop-guard wrapper type — abandoned entries are pruned by `Sender::is_closed`, so
  no caller's signature changes (operator-approved). Base moved from n2 (dropped) through n7 (#1139).

## Restructuring

File-length gate (pr-wrap step 3.5): this PR pushed `packages/tddy-rpc/src/server_engine.rs` from
489 to 534 production lines. Decomposed engine-driven (`tddy-tools restructure`, warm index, one
`move_item` operation, `check --deep` clean, `verify --against 45f639a03`: every statement
accounted for): `ForwardId`, `PeerForwards` and its impls moved to a new crate-root module
`packages/tddy-rpc/src/peer_forwards.rs` (71 lines, `pub(crate)`), leaving `server_engine.rs` at
467 production lines. No hand-moved code, no hand compile fixes, no engine defects. Same scoped
green before and after (`./test -p tddy-rpc`, clippy `-D warnings`, fmt).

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

2026-12-05 — ✅ no gaps. Diff vs `origin/master` is only this PR's files (tddy-rpc engines + two
acceptance suites, Cargo.toml/Cargo.lock for the tddy-limits dep, own docs). `## Responsibility`
fully delivered: no `TODO(rpc-release)`, `unimplemented!` or `todo!` left in `packages/tddy-rpc/src`.
`## Dependencies` clean: no tddy-limits file touched. `## Boundaries` held: no daemon idempotency
work, no tddy-livekit publisher change. No unplanned deletions. Build/tests: `./test -p tddy-rpc`
green (13 suites), `./test -p tddy-livekit` smoke green, clippy `--all-targets -D warnings` clean,
`cargo fmt --check` clean.

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Guard on drop, not on deadline**: a deadline is the caller's; the engine only needs to stop remembering what nobody waits for.
- **Abort on engine drop** rather than a new `shutdown()` call: every owner already drops the engine when its connection ends, so no call site changes.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-rpc-release-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p tddy-rpc`) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-rpc -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
