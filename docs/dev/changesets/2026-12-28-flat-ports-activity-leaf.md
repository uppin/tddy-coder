# 2026-12-28 — The leaf callers of session-activity take its `api` and `rules`, not its implementation

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)), stack
[#1494](https://github.com/uppin/tddy-coder/pull/1478) root, wave 1. `tddy-session-activity` — a
deep module four other crates reached for pid signalling, the activity relay, the hook codec and
session labels — gained an `:api` and a library of its pure rules, and the four callers were
moved onto them, cutting the allowlist rows P64, P168, P186 and P379 (named by id; the rows
themselves, in `allowlist.json` and `MAY_STAY`, are the record). No behaviour change: the guard
(`//tools/flat-dependencies:guard_test`, red on the contract commit) is the acceptance test, and
it is green with the rows deleted.

- `packages/tddy-session-activity/api` (`tddy_session_activity_api`) — the hook request / decision
  codecs over `tddy-service-interface`'s protocol types (the `:api` that #1456 created),
  `ProcessProbe` as two free functions (`is_pid_alive`, `signal_pid` — stateless `kill(2)`
  semantics, not a trait, which would have needed injection through a constructor 300+ test call
  sites build through), and two ports: `NotificationPublisher`, generic over the payload so it
  names no kernel type, and `SessionLabels`, the existing port moved here from
  `service/ports.rs`.
- `packages/tddy-session-activity/rules` (`tddy_session_activity_rules`) — the pure hook-status
  vocabulary (moved here from `tddy-changeset`, which re-exports it at its old paths), the
  active/idle transitions and the Antigravity guard. No I/O; its tests run in place.
- The implementation re-exports both parts, so every old path keeps resolving; the hook codec's
  inline tests moved to `tests/hook_request_unit.rs` and `tests/hook_decision_unit.rs`, and
  `tddy-host-roster`'s real-bus tests (`host_activity_publisher_acceptance`,
  `session_owners`) moved to `whole/wiring-tests` — a wiring-tests-only part, the one place a
  deep module's tests may name another deep module's implementation. Assertions unchanged.
- `tddy-cli-sessions` probes pids through the api; `tddy-demo-vm-service` resolves a session's
  base from the kernel's own `user_paths` (the item it used was a re-export); `tddy-tools` maps
  and decides hooks through the api and runs the guard from the rules;
  `tddy-daemon` injects the bus and the label rule behind the ports, per the streak's rule that a
  port is implemented by its owner and injected only by wiring.
- `bazel/acceptance/flat-ports-activity-leaf.txt` is the node's acceptance list; `crates.json`
  gains the rows for the two new parts and the wiring-tests part.

Restructuring (the file-length gate, measured at wrap; see the PR for the whole record):

- `tddy-daemon`'s `host_roster_wiring.rs` — 637 → 371 production lines; the port adapters moved to
  `host_roster_wiring/adapters.rs` (301). Closed the `oversized-file-host-roster-wiring` record.
- `tddy-host-roster`'s `activity.rs` — 610 → 228; the event vocabulary moved to
  `activity/events.rs` (397). Closed the `oversized-file-activity` record.
- `tddy-session-activity`'s `session_notifications.rs` — 504 → 515, **not split**: #1475
  (`feature/flat-ports/changeset-format`), which lands next in the streak, also modifies it, and
  a split here would conflict on its landing rebase — left for the stack sweep, its record kept
  with the growth noted.

Package entries:
[session-activity](../../packages/tddy-session-activity/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
· [cli-sessions](../../packages/tddy-cli-sessions/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
· [demo-vm-service](../../packages/tddy-demo-vm-service/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
· [host-roster](../../packages/tddy-host-roster/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
· [tools](../../packages/tddy-tools/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
· [daemon](../../packages/tddy-daemon/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
· [changeset](../../packages/tddy-changeset/docs/changesets/2026-12-28-flat-ports-activity-leaf.md)
