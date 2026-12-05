# 2026-12-05 — The peer-discovery loop never replays missed ticks or stalls a runtime worker

**Type:** Fix
**Streak:** `#bounds` 4/13 — [PR #1136](https://github.com/uppin/tddy-coder/pull/1136) (branch `feature/bounds/discovery-tick`, standalone on `master`)

Bursts of 100–364 "synced" lines in one second (2026-12-04 Desktop log) were replayed discovery ticks after 50–180 s stalls, and the codebase-connection watcher's synchronous announcement could hold the discovery tick — a runtime worker — until a network-bound subscriber delivered.

## What changed

- **tddy-daemon-livekit** — the discovery loop's 500 ms sync tick (`crate::sync_tick::sync_tick()` in `packages/tddy-daemon-livekit/src/sync_tick.rs`) builds its interval with `MissedTickBehavior::Skip`: a stall is followed by one sync. The tick helper and its paused-time test live in their own module so `livekit_peer_discovery.rs` does not grow (1,456 production lines before and after; its oversized-file record in `packages/tddy-daemon-livekit/docs/code-issues/` was narrowed with that measurement). `tokio`'s dev-dependency gains the `test-util` feature for paused time.
- **tddy-session-activity** — `CodebaseConnectionWatcher::offer` hands each announcement to the watcher's one ordered delivery thread and waits at most `OFFER_WAIT` (250 ms); fast subscribers still complete inside the call, slow ones finish in order in the background. The announcement text and activity constructors moved to `packages/tddy-session-activity/src/codebase_connection_activity.rs` (engine-driven `move_item`, reexport `outside`), bringing `codebase_connection.rs` from 592 to 486 production lines.

## Verification

- `a_six_second_stall_is_followed_by_one_sync_not_twelve` (paused time) — 1 passed.
- `codebase_connection_offer_does_not_block` — 2 passed; `codebase_connection_acceptance` (fast subscribers stay synchronous) — 20 passed.
- `./test -p tddy-daemon-livekit` — 202 passed, 0 failed. `./test -p tddy-session-activity` — 513 passed, 0 failed (re-run after the module move; `restructure verify` accounts for every statement).
