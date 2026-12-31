# 2026-12-30 — Terminal-rpc callers on its api

**Type:** Refactor

PR #1622 (`#flat-t4` 45) cuts the allowlist rows `P33` (`tddy-agent-launch` to `tddy-terminal-rpc`) and
`P150` (`tddy-daemon-rpc` to `tddy-terminal-rpc`).

- `packages/tddy-terminal-rpc/api` holds `TerminalSession`, `TerminalSessionStore`, `TerminalControl`,
  `LoginShells` and `MAIN_TERMINAL_ID`. They are not re-exported at their old paths.
- `DaemonSessionHost` takes the login-shell lookup (`with_login_shells`); `tddy-daemon` installs
  `tddy_terminal_rpc::login_shell::OsLoginShells`. On a host without one, a resume drops each shell or
  jailed tab that needs a shell, with a reason naming that builder.

## Decisions

- The login shell is a port, not a library function: it reads the passwd database and `$SHELL`.
- The port is optional and its absence is an error. There is no default shell to fall back to. A missing
  installation shows only when a tab is restored, and a dropped tab is also forgotten from its roster.
- `tddy-session-lifecycle` keeps its row (`P312`). 45 of its 121 suites, about 28,400 lines with their
  fixtures, drive the real terminal service and would have to move to wiring parts, and the service would
  have to be built in `tddy-daemon` with a contract part for `terminal_session.proto`.

Durable reference: [`flat-dependencies.md`](../guides/flat-dependencies.md).
