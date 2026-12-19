# 2026-12-19 — An elapsed forward deadline marks the peer unanswered

**Type:** Fix

`LiveKitPeerForwarder::on_deadline_elapsed` routes the elapsed status through `report_outcome`,
whose `DeadlineExceeded` arm already calls `on_unanswered` with the status message — so the
codebase-connection watcher announces the peer disconnected once the debounce passes. Covered by
a unit test against a real watcher with an empty room slot: no LiveKit connected.

`livekit_peer_forwarder.rs` grows 165 → 170 production lines (test module excluded).
`livekit_peer_forwarder` lib run: 1 passed / 0 failed. PR #1261.
