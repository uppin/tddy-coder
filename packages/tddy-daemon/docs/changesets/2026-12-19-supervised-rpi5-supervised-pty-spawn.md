# 2026-12-19 — Supervised spawn-backend wiring (`SpawnBackendChoice`)
**Type:** Feature

`runtime/mount_host.rs` installs the daemon's `SpawnBackendChoice` into `CliSessionManager` (and the `HostCodingAgents` path) at startup: a supervised daemon whose `SpawnBackendChoice` names the supervisor socket routes cross-user PTY spawns through `tddy-spawn` instead of the local fork worker, and resolves agent binaries for `os_user` instead of the daemon user.

Scoped suite `./test -p tddy-daemon`: 366 passed, 1 ignored, 1 failed — the failure is the known environmental LiveKit Docker-port flake (`split_session_resume_acceptance`: testkit container failed to bind a host UDP port, address already in use), unrelated to this change. Measurement note: `mount_host.rs` grew 539 → 543 production lines; the split stays deferred per [the open record](../code-issues/oversized-file-mount-host.md).
