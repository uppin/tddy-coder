# 2026-12-28 — The roster wiring's port adapters got their own module

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)), two changes in one PR:

- `wire_host_roster` links the roster's activity publisher to the session-activity `api`'s
  `NotificationPublisher` and `SessionLabels` ports: the bus and the shared label rule are
  injected behind them, exactly as the owner resolution read labels before (disk, no coding
  agents asked).
- The port adapters (`RosterHostDirectory`, `CoderDerivedParts`, `RosterShells`,
  `RosterDaemonDisk`, `SystemRosterClock`, `NoCoderVaults` and their impls) moved from
  `host_roster_wiring.rs` to `host_roster_wiring/adapters.rs` by the restructuring engine — the
  file-length gate's split (637 → 371 production lines to the tests; `adapters.rs` 301), closing
  the `oversized-file-host-roster-wiring` record. Wiring stays wiring: the composition root and
  its construction helpers are unchanged.
