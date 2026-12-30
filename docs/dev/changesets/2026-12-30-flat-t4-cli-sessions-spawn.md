# 2026-12-30 — CLI sessions off the spawn implementation

**Type:** Refactor

`#flat-t4` 62 takes `tddy-cli-sessions` off `tddy-spawn`'s implementation. The row `P65` leaves the
allowlist.

- `tddy-spawn/api` gains the `UserTerminals` port (a terminal as another OS user), implemented by
  `SupervisorTerminals`; the daemon hands it to the session manager.
- `UserProcesses` gains `run_output_as_user`, and tmux runs through the port. The session host
  installs the runner when it is built. With none installed a tmux run is an error; it no longer runs
  directly.

Durable reference: [spawning as another user](../../../packages/tddy-spawn/docs/spawning-as-another-user.md),
[`tddy-cli-sessions` module layout](../../../packages/tddy-cli-sessions/docs/module-layout.md).
