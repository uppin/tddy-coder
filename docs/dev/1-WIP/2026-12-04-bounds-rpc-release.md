# Changeset: an abandoned RPC call or a closed connection releases everything it held

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one crate, but cancellation/drop semantics in the engine every RPC client and server shares (concurrency and ordering)
**Streak**: `#bounds` 9/14 — `feature/bounds/rpc-release`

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

- The drop guard that removes a pending unary / stream entry (`ClientEngine`).
- `impl Drop for ServerEngine` (or the engine's owner type) aborting all `PeerForwards`.
- Limits `rpc.client.pending` (`Pending`) and `rpc.server.in_flight` (`Pending`), registered per engine with a `role`-free name and an engine label, injectable registry.

## Boundaries

- No change to what the daemon does about an already-acted-on request (TODO second bullet).
- No change to `tddy-livekit`'s publisher (n11) or the outgoing queue size.

## Placement

**Streak:** `#bounds` — n9 of 14
**Unit:** stack `limits` — position 4 of 9 (n1 · n2 · n8 · **n9** · n10 · n11 · n12 · n13 · n14)
**Base:** `feature/bounds/metrics-store` (n8)
**Why stacked:** its limit assertions read n1's registry. Above n2/n8 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` limits | `LimitRegistry`, `LimitHandle`, `InFlight` | each engine registers its two limits; tests read the readings | change the registry or its kinds |

## Draft PR contract

First push: the engines' constructors accept a `LimitRegistry` (defaulting to `process()`), the limit
fields, an empty `Drop for ServerEngine` and a guard type with `// TODO(rpc-release): implement`, plus
the failing tests. Builds clean.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (limit assertions); the release behaviour itself needs nothing else.
**Concurrent with:** n8, n10, n11, n12
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Client drop guards
- [ ] Server abort on drop
- [ ] Limits
- [ ] TODO 2026-11-07 narrowed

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

## Implementation Milestones

- [ ] Unary drop guard
- [ ] Stream drop guard
- [ ] Server abort on drop
- [ ] Limits

## Testing Plan

Integration tests in `tddy-rpc/tests/` over the in-memory envelope transports the existing engine tests
use (confirm the helper in pass 2). Ordering assertions use explicit synchronisation, no sleeps.

## Acceptance Tests

**tddy-rpc** — `packages/tddy-rpc/tests/client_engine_dropped_call.rs`
- `a_unary_call_dropped_before_its_reply_leaves_no_pending_entry`
- `a_reply_arriving_after_its_call_was_dropped_is_ignored`
- `a_server_stream_whose_receiver_is_dropped_leaves_no_pending_entry`
- `pending_calls_read_on_the_client_pending_limit`

**tddy-rpc** — `packages/tddy-rpc/tests/server_engine_connection_end.rs`
- `dropping_the_server_engine_aborts_its_in_flight_streams`
- `an_aborted_forward_sends_nothing_after_the_engine_is_gone`
- `in_flight_requests_read_on_the_server_limit_and_return_to_zero`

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

- **Guard on drop, not on deadline**: a deadline is the caller's; the engine only needs to stop remembering what nobody waits for.
- **Abort on engine drop** rather than a new `shutdown()` call: every owner already drops the engine when its connection ends, so no call site changes.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-rpc-release-initial-discovery.md`)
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
- [ ] Run the touched packages' tests (`./test -p tddy-rpc`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-rpc -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
