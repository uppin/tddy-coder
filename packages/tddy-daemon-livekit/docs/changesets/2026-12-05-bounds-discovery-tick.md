# 2026-12-05 — The discovery sync tick skips missed ticks

**Type:** Fix · **PR:** #1136 (`#bounds` 4/13)

The common-room discovery loop's 500 ms sync tick builds its interval with `MissedTickBehavior::Skip`, so a stall of the sync branch (it awaits `set_metadata`, up to the SDK's 5 s request timeout) is followed by one sync, not by every missed tick replayed back to back. The helper and its paused-time test live in `src/sync_tick.rs`; `src/livekit_peer_discovery.rs` keeps only the call site and does not grow (1,456 production lines before and after).

Cross-package account: [docs/dev/changesets/2026-12-05-bounds-discovery-tick.md](../../../../docs/dev/changesets/2026-12-05-bounds-discovery-tick.md).
