# 2026-12-19 — The RPC participant keeps serving when a peer leaves

**Type:** Fix

`LiveKitParticipant::run` awaited a departed peer's teardown inline, so one stuck forward left the
participant deaf for the rest of the process's life.

- On `ParticipantDisconnected` the loop calls `ServerEngine::detach_peer` and spawns
  `PeerTeardown::finish(PEER_TEARDOWN_BOUND)`.
- Room events pass through `watch_loop("rpc-serve", …)` (`watch_events`), with a `BusyGuard` per
  event (`event_kind` names it); a held event is logged with its backlog.
- `run` grows 120 → 122 lines; the naming and receiver swap are helpers outside it.

Docs: [serve-loop.md](../serve-loop.md). PR #1258.
