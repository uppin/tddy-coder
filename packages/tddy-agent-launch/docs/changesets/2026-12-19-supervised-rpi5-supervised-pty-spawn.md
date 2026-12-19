# 2026-12-19 — Per-user agent binary resolution (`resolve_for_user`)
**Type:** Feature

`HostCodingAgents::resolve_for_user(id, binary_override, os_user, user_shell)` resolves a coding agent for a supervised cross-user launch: daemon-owned deps (`tddy-tools`) resolve on the daemon host, while the agent's own binary resolves inside `os_user`'s environment (`command -v` with `<home>/.local/bin` + `spawn_path_extra` + `PATH`) over `RemoteShell`. An explicit override still names a path of the daemon host; a missing binary fails fast with `ToolError::Unresolvable`.

Covered by `tests/per_user_agent_resolve.rs` (2/2): finds a binary under the target user's home via remote shell when absent from the daemon's own `PATH`, and returns `Unresolvable` when the user shell cannot find it. Scoped suite `./test -p tddy-agent-launch`: 727 passed, 0 failed, 1 ignored. Measurement note: `src/spec_launch.rs` grew 434 → 520 production lines with the per-user path, pushing it past budget; recorded in the new [oversized-file-spec-launch.md](../code-issues/oversized-file-spec-launch.md), split deferred.
