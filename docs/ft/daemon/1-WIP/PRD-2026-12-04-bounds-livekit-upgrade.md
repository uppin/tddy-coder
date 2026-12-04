# The daemon runs livekit 0.12.2, so a failed join no longer leaks its session - PRD

**Date**: 2026-12-04
**PRD Type**: Technical Improvement
**Streak**: `#bounds` 2/14 (`feature/bounds/livekit-upgrade`)

## Affected Features

- [docs/ft/daemon/livekit-peer-discovery.md](../livekit-peer-discovery.md) — discovery and the common room run on the new SDK
- [docs/ft/daemon/session-room.md](../session-room.md) — session rooms run on the new SDK

## Summary

Move every workspace crate from `livekit 0.7.47` / `livekit-api 0.5.2` to `livekit 0.12.2` and the
matching `livekit-api` / `livekit-protocol` / `livekit-signaling` releases. 0.12.2 contains
livekit/rust-sdks #1745 ("a cancelled `Room::connect` leaves its signalling connection open"), which
covers the session dropped without `close()` after a failed `wait_pc_connection` — the leak recorded
in `docs/dev/todo/2026-11-13-livekit-failed-join-leaks-its-session.md`. 0.11.0 and 0.12.0 also fix
remote-participant/track leaks on room close and cancel pending publisher negotiations on close.

## Background

On 2026-12-04 Desktop's webrtc log showed reconnect attempts jump from <60/h to 328/201/296/103/171
per hour, while memory kept growing until the operator killed the app. On 0.7.47 every failed join
leaves an `RtcSession` and its four tasks alive for the life of the process. Upstream fixed it on the
0.12 line only (0.7.53 is the newest 0.7 and lacks it). Operator decision 2026-12-04: upgrade, as a
node of this streak's stack, below the LiveKit backlog fixes so they are written against 0.12 once.

## Proposed Changes

### What's Changing

- Workspace `livekit`/`livekit-api` requirements → the 0.12.2 line (and `livekit-signaling` if the
  crates need it directly); every compile break from 0.8–0.12 fixed in place (non-exhaustive events,
  new error variants, data-stream option split, request-message fields).
- `pin_webrtc_runtime()` stays (the runtime pin is independent of the session fix).
- The `webrtc_runtime_bounded` repro additionally asserts that failed joins leave no tasks behind.

### What's Staying the Same

- Every LiveKit-facing behaviour: RPC envelopes, chunking, broadcasts, metadata, presence, rejoin.
- The compat suite (`tddy-livekit-compat-tests`) is the behaviour gate and must stay green unchanged
  except where an assertion named an SDK type that was renamed.

## Impact Analysis

### Technical Impact

Cargo.toml in every LiveKit crate; Cargo.lock; compile fixes in tddy-livekit, tddy-daemon-livekit,
tddy-daemon, tddy-coder-cli, screen-sharing/VNC crates, testkits. Native `webrtc-sys` binaries change
version (CI cache miss once). Dependency change approved by the operator on 2026-12-04.

### User Impact

None visible; long-running daemons with failing joins stop growing.

## Implementation Plan

One PR: bump, fix compile breaks crate by crate, run the compat suite, extend the repro.

## Acceptance Criteria

- [ ] The workspace builds and the LiveKit compat suite passes on livekit 0.12.2.
- [ ] Ten joins that fail at ICE leave the process's live tokio task count where it started (± the test's own tasks).
- [ ] The runtime stays pinned: threads and descriptors stay bounded across failed joins (existing assertion).

## References

- `docs/dev/1-WIP/2026-12-04-bounds-livekit-upgrade.md` (changeset)
- https://github.com/livekit/rust-sdks/pull/1745 ; https://github.com/livekit/rust-sdks/blob/main/livekit/CHANGELOG.md
