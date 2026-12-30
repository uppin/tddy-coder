# 2026-12-30 — tddy-agent-launch off tddy-pty's implementation

**Type:** Refactor

PR #1601 (`#flat-t4` 46) cuts the allowlist row `P421` (`tddy-agent-launch` -> `tddy-pty`).

- `packages/tddy-pty/api` holds `TERMINAL_VARIABLES` beside `ExitCodeInOutput`.
- `tddy-agent-launch` takes both from `//packages/tddy-pty/api:api`.

## Decisions

- `P434` (`tddy-cli-sessions` -> `tddy-pty`) stands. Its production uses fit behind the `PtySpawner`
  port, but its tests do not: the suites that run a terminal through `CliSessionManager` need a real
  spawner, which a deep module's test may not link. The follow-up is node n46b (`cli-sessions-pty-port`):
  the port gains `adopt_with_exit_hook`, wiring injects `NativePtySpawner`, and those suites move to
  wiring tests.

Durable reference: [`tddy-pty` architecture](../../../packages/tddy-pty/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
