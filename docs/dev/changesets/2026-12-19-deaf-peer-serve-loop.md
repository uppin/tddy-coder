# 2026-12-19 — The RPC participant keeps serving when a peer leaves (#deaf-peer 2/5, PR #1258)

**Type:** Fix · **Packages:** `tddy-rpc`, `tddy-livekit`

2026-12-12 this Mac's RPC participant went deaf for the rest of the process's life after the SFU host
rebooted: the serve loop awaited a departed peer's teardown inline, the teardown awaited every
aborted forward unbounded, and one forward stuck in a blocking call (which a tokio abort cannot
reach) never finished. Nothing logged that the loop had stopped.

- **Detach on the loop, await off it.** `ServerEngine::detach_peer` removes the peer's state (maps
  only); a spawned `PeerTeardown::finish(PEER_TEARDOWN_BOUND)` (5 s) aborts and awaits the forwards,
  warning with each stuck forward's `service/method`. Reconnect-safe: a late teardown touches only
  the handles detached. `on_peer_disconnected` stays as both steps inline. A stuck forward is leaked
  with a warning.
- **`tddy_rpc::loop_watchdog`.** A counting pump plus ticker warns once per event held over 10 s,
  with the event kind and the backlog; quiet loops report nothing.
- **Wiring.** `tddy-livekit` `participant/serve.rs` reads events through `watch_loop` and detaches
  on `ParticipantDisconnected`; no LiveKit test (compat suite on CI).
- **Seen, not changed.** `route_bidi_continuation` holds the `active_bidi_sessions` lock across
  `send().await` — recorded in
  [the todo](../todo/2026-12-19-rpc-bidi-continuation-holds-sessions-lock-across-send.md).
- Other consumers: `tddy-tauri-rpc` still awaits `on_peer_disconnected`, now bounded at 5 s.

Docs: [tddy-rpc](../../../packages/tddy-rpc/docs/peer-teardown-and-loop-watchdog.md),
[tddy-livekit](../../../packages/tddy-livekit/docs/serve-loop.md),
[daemon feature](../../ft/daemon/livekit-peer-discovery.md#rpc-participant-availability).
