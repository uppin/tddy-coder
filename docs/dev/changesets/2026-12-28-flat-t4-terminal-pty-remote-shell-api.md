# 2026-12-28 — Terminal, PTY and remote-shell callers hold interfaces

**Type:** Refactor

PR #1548 (`#flat-t4` 8) cuts the allowlist rows `P66` (`tddy-cli-sessions` → `tddy-terminal-rpc`),
`P368` (`tddy-tool-engine` → `tddy-remote-shell`), `P382` (`tddy-tools` → `tddy-terminal-rpc`),
`P407` (`tddy-worktree-service` → `tddy-remote-shell`), `P506` (`tddy-sandbox-runner` → `tddy-pty`),
`P557` (`tddy-terminal-rpc` → `tddy-pty`) and `T27` (`tddy-service` → `tddy-terminal-rpc`) without a
behaviour change. `P344` (`tddy-spawn` → `tddy-remote-shell`) and `P434` (`tddy-cli-sessions` →
`tddy-pty`) stay.

- New interfaces `tddy-pty/api` (with the `PtySpawner` port) and `tddy-terminal-rpc/api`, and a
  library part `tddy-pty-terminal`; `tddy-remote-shell/api` gains the `SshShells` port.
- The os-user PTY wrapper moves to `tddy-cli-sessions`, its only caller.
- The `tddy-tools` binary passes `NativePtySpawner` to the relay; the daemon passes
  `OpenSshShells` to the remote-git service.
- Suites that need a real ssh transport or PTY run in `whole/wiring-tests` of `tddy-tool-engine` and
  `tddy-worktree-service`, and in `tddy-tools-cli`.
- Code-issue measurement: `tddy-pty` `runtime.rs` 695 → 645 production lines (stays open).

Durable reference: [`packages/tddy-pty/docs/architecture.md`](../../../packages/tddy-pty/docs/architecture.md),
[`terminal-session-service.md`](../../../packages/tddy-terminal-rpc/docs/terminal-session-service.md) and
[`tddy-remote-shell`](../../../packages/tddy-remote-shell/docs/architecture.md).
