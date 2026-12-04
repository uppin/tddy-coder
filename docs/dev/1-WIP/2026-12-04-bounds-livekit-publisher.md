# Changeset: a LiveKit connection that has ended stops costing anything

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — one crate (tddy-livekit) but connection-lifetime and cancellation semantics across publisher, participant, chunking and client loops; one compat test against a LiveKit server
**Streak**: `#bounds` 10/13 — `feature/bounds/livekit-publisher`
**PR**: #1142 — https://github.com/uppin/tddy-coder/pull/1142
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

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

- `SharedPublisher::{end, with_limits}`, `publisher::{CONNECTION_ENDED, RETRYING_LIMIT}`: a publish on an ended connection fails at once; ending releases publishes waiting on a retry; `end()` is called when the participant's run ends.
- `impl Drop for LiveKitParticipant` closing its `Room`.
- `chunking::{MAX_CHUNKS_PER_MESSAGE, INCOMPLETE_MESSAGE_DEADLINE, ChunkError::TooManyChunks, PeerReassemblers}`, `ChunkReassembler::{accept_at, pending_messages}`; `serve.rs` using `PeerReassemblers` and forgetting a peer on `ParticipantDisconnected`.
- Limit `livekit.publisher.retrying` (`Queue`).
- The dig's signalling probes as regression guards, and the dig's findings in `docs/dev/todo/2026-11-13-livekit-failed-join-leaks-its-session.md`.
- **Out of scope (pass-2 revision):** `client_factory` table pruning, the `RpcClient` loop lifetime (a few bytes per discovery reconnect; testable only against a real `Room`) and the `tddy-coder`-only `serve.rs` metadata loops.

## Boundaries

- No outbox change (n11), no counters (n13), no rejoin of session rooms.
- Wire format and frame budget unchanged.

## Placement

**Streak:** `#bounds` — n10 of 13
**Unit:** stack `limits` — position 5 of 8 (n1 · n7 · n8 · n9 · **n10** · n11 · n12 · n13)
**Base:** `feature/bounds/coder-kinds` (n9)
**Why stacked:** registers n1 limits. Above n7–n9 for line order only. (Was also stacked on the dropped n2 livekit-upgrade; written for livekit 0.7.47 now.)

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` (#1131) limits | `LimitRegistry`, `LimitHandle`, `InFlight` | two limits registered by the publisher and reassembler | change the registry, its kinds or `LimitReading` |

## Draft PR contract

First push: `PublishError::ConnectionEnded`, `SharedPublisher::end`, the reassembler constants and methods,
the lifetime guard type, with `// TODO(livekit-publisher): implement`, and the failing tests. Builds clean on
0.7.47.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 (limit assertions) is green.
**Concurrent with:** n7, n8, n9, n11
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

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

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(livekit-publisher)` bodies;
do not rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. LiveKit tests need Docker (`./run-livekit-testkit-server`
then `export LIVEKIT_TESTKIT_WS_URL=…`); a `wait_pc_connection` flake on this Mac is known — rerun that suite alone.

1. **Fail fast on an ended connection** — `packages/tddy-livekit/src/participant/publisher.rs`.
   `end()`: `self.ended.store(true, SeqCst)` then `self.notify.notify_waiters()`. In `publish_data`: before
   the loop and after every wake, `if self.ended.load(SeqCst) { return Err(CONNECTION_ENDED.to_string()) }`.
   While the loop waits (the `select!`), hold `let _waiting = self.retrying.enter();` (take it once, before
   the first wait). Remove the `allow(dead_code)` / `expect(dead_code)` attributes — clippy then proves
   everything is used.
2. **Call `end()`** — `packages/tddy-livekit/src/participant/serve.rs` `run`: when the run loop exits (event
   stream ended, `Disconnected`, shutdown) call `end()` on the participant's `SharedPublisher` (the
   reconnectable drain holds one; `participant.rs:290-295` builds it in `join`).
   → `./dev cargo test -p tddy-livekit --lib connection_end_tests`
3. **Room close on drop** — `packages/tddy-livekit/src/participant.rs`, `impl Drop for LiveKitParticipant`:
   `let room = self.room.clone(); if let Ok(handle) = tokio::runtime::Handle::try_current() {
   handle.spawn(async move { let _ = room.close().await; }); }` (check `Room: Clone` on 0.7.47; if not,
   hold the room in an `Arc` field). Also close it at the end of `serve`/`run` explicitly.
   → `./dev cargo test -p tddy-livekit-compat-tests --test failed_join_signalling`
4. **Bounded reassembly** — `packages/tddy-livekit/src/chunking.rs`. Store `first_seen: Instant` in
   `PendingMessage`. `accept_at`: first `self.pending.retain(|_, p| now.duration_since(p.first_seen) <
   INCOMPLETE_MESSAGE_DEADLINE)`; parse the header as `accept` does and refuse `total_chunks >
   MAX_CHUNKS_PER_MESSAGE` with `ChunkError::TooManyChunks { announced }` before allocating; then accept.
   Make `accept` call `accept_at(frame, Instant::now())`. `PeerReassemblers::forget`:
   `self.by_peer.remove(peer)`.
5. **Use `PeerReassemblers` in `serve.rs`** — replace the `HashMap<Option<ParticipantIdentity>,
   ChunkReassembler>` (`serve.rs:67`, `:288-295`) with `PeerReassemblers<Option<ParticipantIdentity>>`,
   and call `forget(&Some(identity))` on `RoomEvent::ParticipantDisconnected` (`serve.rs:204-212`).
   → `./dev cargo test -p tddy-livekit --lib chunking`
6. **Gates** — `./test -p tddy-livekit`; the compat suite `./dev cargo test -p tddy-livekit-compat-tests
   --no-fail-fast`; clippy `--no-deps` on both; `./dev cargo fmt`.

Do **not**: change the wire format, `MAX_CHUNK_FRAME_BYTES`, the broadcast limit or the 256-frame queue;
touch the outbox (n11 #1143) or counters (n13 #1145); upgrade livekit.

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

Approved by the operator 2026-12-04.

**tddy-livekit** — `packages/tddy-livekit/src/participant/publisher.rs` (`connection_end_tests`, paused time)
- `a_publish_after_the_connection_ended_fails_at_once` — ❌
- `ending_the_connection_releases_a_publish_that_was_waiting_on_a_retry` — ❌
- `publishes_waiting_on_a_retry_read_on_the_retrying_limit` — ❌

**tddy-livekit** — `packages/tddy-livekit/src/chunking.rs` (tests)
- `a_message_claiming_more_chunks_than_the_cap_is_refused` — ❌
- `an_incomplete_message_is_evicted_after_its_deadline` — ❌
- `an_incomplete_message_within_its_deadline_is_kept` — ✅ guard
- `a_forgotten_peer_s_partial_messages_are_dropped` — ❌

**tddy-livekit-compat-tests** — `packages/tddy-livekit-compat-tests/tests/failed_join_signalling.rs` (LiveKit testkit)
- `dropping_a_participant_takes_it_out_of_the_room` — ❌ (reproduced on 0.7.47: still in the room after 5 s)
- `failed_and_cancelled_joins_leave_no_signalling_connection_open` — ✅ guard (n2 dig)
- `the_signalling_probe_sees_a_connected_participant` — ✅ guard (probe sanity)

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) n2 (livekit-upgrade) dropped — this node targets livekit 0.7.47 and its base
  is n9 (#1141); (2) `client_factory` table pruning, the `RpcClient` loop lifetime and the `tddy-coder`-only
  `serve.rs` metadata loops left out as small (operator-approved); (3) the dig's signalling probes live here
  as guards; (4) `tokio` dev-dependency gains `test-util` (paused time). Reproduced on 0.7.47: a dropped
  participant stays in its room.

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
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
