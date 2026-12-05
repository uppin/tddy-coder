# 2026-12-05 — A LiveKit connection that has ended stops costing anything

**Type:** Fix · PR [#1142](https://github.com/uppin/tddy-coder/pull/1142) (`#bounds` 10/13, stack `limits`, position 5 of 8)

In `tddy-livekit`, an ended connection releases what it held. `SharedPublisher` fails a publish at
once with `CONNECTION_ENDED` after `end()` (called when the participant's `serve` run finishes)
instead of 30 × 500 ms of retries against a dead participant, and publishes waiting on a retry
count on the `livekit.publisher.retrying` (`Queue`) limit from `tddy-limits` (#bounds n1, #1131) —
the registry, its kinds and `LimitReading` are consumed, not changed. Dropping a
`LiveKitParticipant` closes its `Room`. `ChunkReassembler` refuses a message announcing more than
2,048 chunks, evicts an incomplete message after 60 s, and `participant/serve.rs` forgets a
disconnected peer's reassembler; pending reassemblies count via `pending_messages()`.
`client_factory` pruning, the `RpcClient` loop lifetime and the `tddy-coder`-only metadata loops
stay out, operator-approved. The failed-join signalling probes from the n2 dig live on as compat
regression guards; the upstream session-leak entry in `docs/dev/todo/` gained this node's
measurements and stays open, as does the cheap-RPC test-placement entry.

Validation: `./test -p tddy-livekit -p tddy-livekit-compat-tests` against the testkit server —
34 suites, 133 passed, 0 failed (54 lib tests; `failed_join_signalling` 3/3). `cargo fmt --all
--check` and scoped clippy `--no-deps -- -D warnings` clean. No touched file reaches 500
production lines, so no length record is owed. The one claimed code-issue record,
`packages/tddy-livekit/docs/code-issues/complexity-participant-run.md`, was re-measured unchanged
and its refactor is deferred to the #bounds sweep node (operator 2026-12-05).

Per-package accounts: [tddy-livekit](../../../packages/tddy-livekit/docs/changesets/2026-12-05-bounds-livekit-publisher.md),
[tddy-livekit-compat-tests](../../../packages/tddy-livekit-compat-tests/docs/changesets/2026-12-05-bounds-livekit-publisher.md).
Feature: [RPC multi-transport](../../ft/coder/rpc-multi-transport.md#engine-lifetime-abandoned-calls-and-ended-connections).
Daemon changelog: [2026-12-05-bounds-livekit-publisher.md](../../ft/daemon/changelog/2026-12-05-bounds-livekit-publisher.md).
