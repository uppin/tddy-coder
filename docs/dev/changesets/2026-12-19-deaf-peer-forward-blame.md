# 2026-12-19 — A forward timeout names the daemon that did not answer; project-home caller confirmation asks the owner first

**Type:** Fix
**PR:** [#1259](https://github.com/uppin/tddy-coder/pull/1259) (`#deaf-peer` 3/5, standalone)

A forward to a healthy daemon failed with *"timed out after 30s: the peer is in the common room but its
RPC participant did not answer"* because a **third** daemon was silent: the receiving daemon confirmed a
project-home caller by asking every peer `ListSessions` one after the other, each with the full 30 s
forward deadline, so the caller's own 30 s forward always expired first and blamed the wrong daemon.

- **`tddy-daemon-kernel`** — `peer_forward_deadline_status` says
  `forwarding {service}/{method} to daemon {peer}: no answer within {N} s`.
- **`tddy-daemon-rpc`** — new `exec_tool/home_caller_confirmation.rs` (`SessionsAsker`,
  `confirm_home_caller`, `confirmation_deadline`, `forwarding_daemon`). The forwarding daemon (the
  transport's `daemon-<id>` sender identity, a hint only) is asked first; if it does not confirm, every
  other peer is asked at once and the first self-reported row wins; the whole confirmation is bounded at
  half `peer_forward_timeout` (at least 1 s), and the refusal names the silent daemons. The two
  ExecuteTool handlers read the hint. `ask_every_peer_for_sessions` and `home_caller_confirmed_at_owner`
  are replaced by `confirm_caller_at_owner`.
- Suites quoting the old text (`common_room_forwarding.rs`, `session_attach_cross_host_acceptance.rs`,
  the `DisconnectReason::DidNotAnswer` doc comment) updated.

Measurements: `ports.rs` 508 → 509 production lines (recorded oversized file, still open);
`project_home_remote.rs` 475 → 460; new module 171.

Feature docs: [project-concept.md § Project-home tools](../../ft/daemon/project-concept.md),
[livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md).
