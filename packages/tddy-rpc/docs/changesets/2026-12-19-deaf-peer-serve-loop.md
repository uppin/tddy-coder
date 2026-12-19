# 2026-12-19 — Peer teardown never blocks a serve loop; a watchdog reports a held event

**Type:** Fix

`ServerEngine::on_peer_disconnected` awaited every aborted forward with no bound, so a forward stuck
in a blocking call held the caller — the LiveKit serve loop — forever.

- **Teardown in two steps.** `ServerEngine::detach_peer` (map removals only) returns a
  `PeerTeardown`; `PeerTeardown::finish(within)` aborts and awaits the forwards bounded, warns
  naming each one still running (`service/method`) and returns their labels. `PEER_TEARDOWN_BOUND`
  is 5 s; `on_peer_disconnected` is both steps inline. `PeerForwards` stores each forward with its
  label and `detach` replaces `abort_all`.
- **`loop_watchdog` module.** `watch_loop`, `LoopWatchdog::begin` / `BusyGuard`, `LoopStall`,
  `SERVE_LOOP_STALL_AFTER` (10 s) and `log_stall`: one warning per event held past the threshold,
  with its kind and the backlog behind it.
- tokio gains the `time` feature in the normal dependencies and `test-util` in the dev-dependencies.

Docs: [peer-teardown-and-loop-watchdog.md](../peer-teardown-and-loop-watchdog.md). PR #1258.
