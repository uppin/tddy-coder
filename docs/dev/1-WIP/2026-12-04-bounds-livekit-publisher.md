# Changeset: a LiveKit connection that has ended stops costing anything

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one crate (tddy-livekit) but connection-lifetime and cancellation semantics across publisher, participant, chunking and client loops; one compat test against a LiveKit server
**Streak**: `#bounds` 11/14 — `feature/bounds/livekit-publisher`

## Initial Discovery

[2026-12-04-bounds-livekit-publisher-initial-discovery.md](./2026-12-04-bounds-livekit-publisher-initial-discovery.md) — Exploration 4 § Gap 1 (`tddy-livekit` rows, the SDK `Room` lifetime) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-livekit/docs/code-issues/complexity-participant-run.md` | **⚠ DURING.** Room close on end of run is added by extracting a small lifetime guard, not by growing `run`; re-measure at wrap. |
| [2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md](../todo/2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md) | **⚠ DURING.** Behaviour tests are unit tests over doubles in `tddy-livekit`; the single LiveKit test (room close) goes in `tddy-livekit-compat-tests`. |

## Affected Packages

- **tddy-livekit**: `src/participant/publisher.rs`, `src/participant.rs`, `src/participant/serve.rs`, `src/chunking.rs`, `src/client.rs`, `src/client_factory.rs`
- **tddy-livekit-compat-tests**: `tests/participant_room_close.rs` (new)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-livekit-publisher.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-livekit-publisher.md)
- [docs/ft/coder/session-participant-rpc.md](../../ft/coder/session-participant-rpc.md)

## Summary

`SharedPublisher` fails a publish at once with `PublishError::ConnectionEnded` once its connection has
ended, keeping its bounded retries only while the SDK is reconnecting. A participant's `Room` is closed
when the participant is dropped or its run ends, and the per-run metadata loops end with the run.
`ChunkReassembler` refuses a message announcing more than `MAX_CHUNKS_PER_MESSAGE` chunks, evicts an
incomplete message after `INCOMPLETE_MESSAGE_DEADLINE`, and a disconnected peer's reassembler is dropped.
An `RpcClient`'s event loop ends when its last client is dropped; the shared factory forgets rooms that are
gone. Publishes waiting on a retry and partial messages are limits.

## Background

814 `publish_data failed after 30 retries during reconnection` lines (2026-12-04): `SharedPublisher::update`
is only called by `connect_for_reconnect`, so after a connection ends every queued frame pays 15 s of
retries against a dead participant. The SDK `Room` has no `Drop` and `tddy-livekit` never calls `close()`;
`reassemblers` are never pruned and `ChunkReassembler` trusts the wire's `total_chunks`; the
`client.rs:66-121` loop and `client_factory.rs:46-72` registry outlive their clients.

## Responsibility

- `PublishError::ConnectionEnded` and the publisher's "connection ended" state (`SharedPublisher::end`).
- Room close on participant drop / end of run (a participant lifetime guard).
- `ChunkReassembler::{MAX_CHUNKS_PER_MESSAGE, INCOMPLETE_MESSAGE_DEADLINE, evict_expired, forget_peer}`.
- `RpcClient` loop lifetime; `client_factory` pruning of dead `Weak` entries.
- Limits `livekit.publisher.retrying` (`Queue`) and `livekit.reassembly.pending` (`Pending`, drops = evictions).

## Boundaries

- No outbox change (n12), no counters (n14), no rejoin of session rooms.
- Wire format and frame budget unchanged.

## Placement

**Streak:** `#bounds` — n11 of 14
**Unit:** stack `limits` — position 6 of 9 (n1 · n2 · n8 · n9 · n10 · **n11** · n12 · n13 · n14)
**Base:** `feature/bounds/coder-kinds` (n10)
**Why stacked:** written against n2's livekit 0.12.2; registers n1 limits. Above n8–n10 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` limits | `LimitRegistry`, `LimitHandle`, `InFlight` | two limits registered by the publisher and reassembler | change the registry, its kinds or `LimitReading` |
| `n2` livekit-upgrade | the workspace on livekit 0.12.2 | `Room::close`, connection-state and event types as of 0.12 | bump or pin any livekit crate, or patch the SDK |

## Draft PR contract

First push: `PublishError::ConnectionEnded`, `SharedPublisher::end`, the reassembler constants and methods,
the lifetime guard type, with `// TODO(livekit-publisher): implement`, and the failing tests. Builds clean on
0.12.2.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 (limit assertions) and n2 (0.12 APIs) are green.
**Concurrent with:** n8, n9, n10, n12
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Fail-fast publisher
- [ ] Room close on drop / end of run; serve loops tied to the run
- [ ] Reassembly bounds
- [ ] Client loop + factory pruning
- [ ] Limits

## Technical Changes

### State A

- `participant/publisher.rs:44-65` 30 × ≥500 ms; `:126-170` drain; `:139-145` stops mid-message.
- `participant.rs:173-175` only `connect_for_reconnect` updates; `:290-295` new publisher per `join`; `:117,138,292` 256-frame queue.
- `participant/serve.rs:22-62` metadata loops never aborted; `:67-68` `reassemblers` never pruned; `:204-212` disconnect.
- `chunking.rs:158-197` `pending` with no eviction, `total_chunks` uncapped.
- `client.rs:66-121` loop ends with the room's event stream; `client_factory.rs:46-49,61-72` registry entries never removed.

### State B

- `publish_data` → `Err(ConnectionEnded)` immediately after `end()`; retries only while reconnecting.
- Participant drop or run end → `Room::close()` (awaited where async, spawned on drop).
- Reassembler refuses `total_chunks > MAX_CHUNKS_PER_MESSAGE`; evicts incomplete messages older than the deadline on each insert; `forget_peer` on disconnect.

### Delta

- tddy-livekit modules listed above; unit tests in each module's test file.
- `tddy-livekit-compat-tests/tests/participant_room_close.rs`.

## Implementation Milestones

- [ ] Publisher end + fail-fast
- [ ] Room close + serve loop lifetime
- [ ] Reassembly bounds
- [ ] Client/factory lifetime
- [ ] Limits

## Testing Plan

Unit tests over doubles (a `LocalParticipant`-like publish seam, synthetic chunk frames, paused time for the
deadline). One compat test with the testkit server for room close, because "the other side sees it leave"
is a LiveKit fact.

## Acceptance Tests

**tddy-livekit** — `packages/tddy-livekit/src/participant/publisher.rs` (unit)
- `a_publish_after_the_connection_ended_fails_at_once`
- `a_publish_during_a_reconnect_succeeds_once_the_connection_is_back`
- `publishes_waiting_on_a_retry_read_on_the_retrying_limit`

**tddy-livekit** — `packages/tddy-livekit/src/chunking.rs` (unit)
- `a_message_claiming_more_chunks_than_the_cap_is_refused`
- `an_incomplete_message_is_evicted_after_its_deadline`
- `a_forgotten_peer_s_partial_messages_are_dropped`

**tddy-livekit** — `packages/tddy-livekit/src/client_factory.rs` / `client.rs` (unit)
- `dropping_the_last_client_of_a_room_ends_its_event_loop`
- `the_factory_holds_no_entry_for_a_dropped_room`

**tddy-livekit-compat-tests** — `packages/tddy-livekit-compat-tests/tests/participant_room_close.rs`
- `dropping_a_participant_takes_it_out_of_the_room`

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

- **Fail fast on an ended connection, keep retries while reconnecting**: the 30 × 500 ms loop is right for an SDK-side reconnect and wrong after the connection is gone.
- **Evict on insert** (no timer task) so the reassembler needs no background task of its own.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-livekit-publisher-initial-discovery.md`)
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
- [ ] Run the touched packages' tests (`./test -p tddy-livekit`, `./test -p tddy-livekit-compat-tests`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-livekit -- -D warnings`, `cargo clippy -p tddy-livekit-compat-tests -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
