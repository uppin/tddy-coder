# 2026-11-07 — A dropped RPC call leaves its pending entry in the client engine

**Category:** Deferred from `#agent-tools` 23/28 (`feature/agent-tools/bounded-waits`)
**Source:** `packages/tddy-rpc/src/client_engine.rs:70`, `:105-123`; found while bounding the supervisor client's calls in `packages/tddy-supervisor/src/client.rs` (change history `docs/dev/changesets/2026-11-07-bounded-session-waits.md`)
**Status:** Narrowed by PR #1140 (2026-12-05) — the pending-entry leak is fixed; only the idempotency/reconcile question below remains open.

## What is there

`ClientEngine` forgets a pending call whose unary future or server-stream receiver is dropped: abandoned entries in `pending_unary` / `pending_streams` are pruned via `Sender::is_closed` on registration and on `pending_calls`, and a reply arriving for a pruned entry is ignored. Timed-out calls therefore leave no entry behind for the life of the connection.

## Why it matters

- **The side effect is unknown to the caller.** A timed-out request may already have been acted on by
  the supervisor, for example a spawn or a scope. The daemon is never told, because the reply is
  dropped on arrival.

## Why it was deferred

The engine is shared by every RPC client in the workspace, so a change to its cancellation semantics
reaches all of them. It is not part of the deadline work, which only needs each call to fail in time.
The bounded-waits changeset ships the deadlines and records this leak as debt.

## What a fix needs

- Decide what the daemon does about a request the supervisor may already have acted on. Removing the
  entry alone does not answer that. It needs a protocol-level answer, such as an idempotency key or a
  reconcile on the next status read.
