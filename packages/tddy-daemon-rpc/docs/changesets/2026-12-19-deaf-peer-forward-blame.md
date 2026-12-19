# 2026-12-19 — Caller confirmation asks the forwarding daemon first, then every peer at once

**Type:** Fix
**PR:** [#1259](https://github.com/uppin/tddy-coder/pull/1259) (`#deaf-peer` 3/5)

`exec_tool/home_caller_confirmation.rs` (new, 171 production lines): `SessionsAsker`,
`confirm_home_caller`, `confirmation_deadline` (half the forward timeout, at least 1 s) and
`forwarding_daemon` (the `daemon-` sender identity, a hint only). `project_home_remote.rs`
(475 → 460 lines) asks through `PeerRouting::rpc_served_by_peer` in `confirm_caller_at_owner`; `ports.rs`
(508 → 509, recorded oversized file) reads the hint in both ExecuteTool handlers. The refusal names the
silent daemons. Tests on paused tokio time (`tokio` `test-util` as a dev-dependency).

Cross-package record:
[`2026-12-19-deaf-peer-forward-blame`](../../../../docs/dev/changesets/2026-12-19-deaf-peer-forward-blame.md).
