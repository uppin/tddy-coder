# 2026-12-19 — A forward timeout names the daemon that did not answer

**Type:** Fix
**PR:** [#1259](https://github.com/uppin/tddy-coder/pull/1259) (`#deaf-peer` 3/5)

`peer_forward_deadline_status` reads `forwarding {service}/{method} to daemon {peer_id}: no answer
within {N} s`, replacing the text that asserted the peer's RPC participant had not answered. Pinned by
`tests/common_room_forwarding.rs`.

Cross-package record:
[`2026-12-19-deaf-peer-forward-blame`](../../../../docs/dev/changesets/2026-12-19-deaf-peer-forward-blame.md).
