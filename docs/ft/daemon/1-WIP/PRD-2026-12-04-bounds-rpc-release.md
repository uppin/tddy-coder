# An abandoned RPC call or a closed connection releases everything it held - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 8/13 (`feature/bounds/rpc-release`)

## Affected Features

- [docs/ft/coder/rpc-multi-transport.md](../../coder/rpc-multi-transport.md) — the shared RPC engines' lifetime rules

## Summary

`tddy-rpc`'s two engines stop growing with abandoned work. On the client side, dropping a unary call's
future or a server-stream's receiver removes its pending entry at once, so timed-out calls no longer
accumulate in `pending_unary` / `pending_streams`. On the server side, when the engine is dropped —
because the connection it served has ended — every in-flight request task it spawned is aborted
instead of running on and pushing into a dead outgoing channel. Pending calls and in-flight requests
are registered as `tddy-limits` limits (`rpc.client.pending`, `rpc.server.in_flight`).

## Background

`docs/dev/todo/2026-11-07-rpc-dropped-call-leaves-pending-entry.md` records the client leak; the
2026-12-04 Desktop log (559 request timeouts, 814 publish failures, ~300 reconnects/h) is the
condition under which both leaks grow fastest: every timed-out peer forward leaves an entry, and every
connection that ends mid-request leaves its handler tasks parked on a send that cannot succeed.

## Proposed Changes

### What's Changing

- `ClientEngine`: a drop guard on each call and stream removes its pending entry.
- `ServerEngine`: aborting every spawned forward on drop; `PeerForwards` empty afterwards.
- Both engines register their pending/in-flight counts as limits.

### What's Staying the Same

- Wire protocol, request ids, deadlines, the 256-frame outgoing queue.
- What happens to a request the remote side already acted on (idempotency stays an open question in
  the TODO; this node does not answer it).

## Impact Analysis

### Technical Impact

`tddy-rpc` only (+ a `tddy-limits` dependency). Every RPC client and server in the workspace inherits it.

### User Impact

None visible.

## Implementation Plan

One PR in `tddy-rpc`, unit tests over in-memory transports.

## Acceptance Criteria

- [ ] A unary call whose future is dropped before its reply leaves no pending entry; a late reply for it is ignored.
- [ ] A server stream whose receiver is dropped leaves no pending entry.
- [ ] Dropping a server engine with streaming requests in flight aborts their tasks; none sends afterwards.
- [ ] Pending calls and in-flight requests read on their limits, and return to 0 when the work ends.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-rpc-release.md` (changeset)
