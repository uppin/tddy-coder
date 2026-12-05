# 2026-12-05 — A LiveKit connection that has ended stops costing anything

**Type:** Fix · PR [#1142](https://github.com/uppin/tddy-coder/pull/1142) (`#bounds` 10/13, stack `limits`)

`SharedPublisher` fails a publish at once with `CONNECTION_ENDED` once its connection has ended —
`end()` is called when the participant's `serve` run finishes, releases publishes already waiting
on a retry, and keeps the bounded 30× retry loop only while the SDK is reconnecting. Publishes
waiting on a retry count on the `livekit.publisher.retrying` (`Queue`) limit, registered in the
process `LimitRegistry` by default with a per-publisher registry available via `with_limits`.
Dropping a `LiveKitParticipant` closes its `Room` (held in an `Arc`; the SDK `Room` has no
`Drop`), so the engine, its tasks and the server-side presence leave with it.

`ChunkReassembler` refuses a frame announcing more than `MAX_CHUNKS_PER_MESSAGE` (2,048) chunks
with `ChunkError::TooManyChunks`, evicts an incomplete message older than
`INCOMPLETE_MESSAGE_DEADLINE` (60 s) on the next insert, and exposes `pending_messages()`.
`participant/serve.rs` reassembles per sender through `PeerReassemblers` and forgets a peer's
partial messages on `ParticipantDisconnected`. Wire format, the 60,000-byte frame budget, the
broadcast limit and the 256-frame queue are unchanged. Out of scope, operator-approved:
`client_factory` table pruning, the `RpcClient` event-loop lifetime and the `tddy-coder`-only
`serve.rs` metadata loops.

Validation: scoped `./test -p tddy-livekit -p tddy-livekit-compat-tests` against the LiveKit
testkit server — 34 suites, 133 passed, 0 failed (54 lib tests including the three
`connection_end_tests` and the four chunking bounds tests; the compat room-close suite in
[tddy-livekit-compat-tests](../../../tddy-livekit-compat-tests/docs/changesets/2026-12-05-bounds-livekit-publisher.md)).
`cargo fmt --all --check` clean; scoped clippy `--no-deps -- -D warnings` clean. No touched file
reaches 500 production lines (publisher 226, participant 438, serve 346, chunking 305).
`complexity-participant-run` was re-measured at wrap: unchanged (`run` spans
`participant/serve.rs:19–217`); its `extract_method` refactor is deferred to the #bounds sweep
node (operator 2026-12-05) and stays open in
`packages/tddy-livekit/docs/code-issues/complexity-participant-run.md`. Neither
`docs/dev/todo/` prerequisite was resolved here, so both entries stay: the failed-join upstream
entry gained this node's measurements, and the cheap-RPC test-placement entry is untouched.

Feature: [RPC multi-transport](../../../../docs/ft/coder/rpc-multi-transport.md#engine-lifetime-abandoned-calls-and-ended-connections).
Cross-package account: [docs/dev/changesets/2026-12-05-bounds-livekit-publisher.md](../../../../docs/dev/changesets/2026-12-05-bounds-livekit-publisher.md).
