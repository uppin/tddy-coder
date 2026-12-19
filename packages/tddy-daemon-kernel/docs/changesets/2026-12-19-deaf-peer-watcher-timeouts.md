# 2026-12-19 — The common room reports elapsed forward deadlines to the forwarder

**Type:** Fix

On `Err(Elapsed)` — in `forward_to_peer_within` and on the stream-open arm of
`open_relayed_stream` — the common room builds the deadline status once, calls
`forwarder.on_deadline_elapsed(peer_id, &status)`, and returns it. An answered forward reports
nothing; the guard test pins that. Mid-stream idle stays unreported by design (see the
`deaf-peer-relay-idle-unreported` todo).

`peer_forwarding.rs` grows 339 → 343 production lines. Kernel + extensions scoped run:
336 passed / 0 failed, including 18 in `common_room_forwarding`. PR #1261.
