# 2026-12-30 — Spawning a session's process behind an interface

**Type:** Refactor

`tddy-spawn/api` holds the `SessionSpawner` port, which `BackendSessionSpawner` implements.
`SpawnOptions` and `SpawnResult` are the api's; the LiveKit credentials of a spawn are
`tddy-daemon-kernel-config`'s.

[Cross-package entry](../../../../docs/dev/changesets/2026-12-30-flat-t4-session-spawn-port.md).
