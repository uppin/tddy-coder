# 2026-12-28 — The hook codec, process probes and leaf ports became the crate's `api`, with its pure rules beside it

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)). The reusable surface of
`tddy-session-activity` is now two parts beside the implementation, both re-exported so every old
path keeps resolving:

- `api/` (`tddy_session_activity_api`) — the hook request / decision codecs over
  `tddy-service-interface`'s protocol types, the host's process-table probes (`is_pid_alive`,
  `signal_pid`, free functions rather than a trait: stateless `kill(2)` semantics), and the two
  ports a leaf crate consumes: `NotificationPublisher` (generic over the payload, so it names no
  kernel type) and `SessionLabels` (the label port moved here from `service/ports.rs`).
- `rules/` (`tddy_session_activity_rules`) — the pure hook-status vocabulary (moved here from
  `tddy-changeset`, which re-exports it at its old paths), the active/idle transitions and the
  Antigravity orchestrator guard.

`tddy-cli-sessions`, `tddy-demo-vm-service`, `tddy-host-roster` and `tddy-tools` were moved onto
the parts they need, cutting the allowlist rows P64, P168, P186 and P379; `tddy-daemon` injects
the bus and the label rule behind the ports. The `NotificationPublisher` port is what
`tddy-host-roster`'s activity publisher now publishes through (see the
[tddy-host-roster entry](../../tddy-host-roster/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)).
No behaviour change: the hook codec's inline tests moved to `tests/hook_request_unit.rs` and
`tests/hook_decision_unit.rs` unchanged but for their home.
