# 2026-12-30 — `tddy-session-lifecycle` still builds the terminal service (`P312`)

**Category:** Deferred — decided at PR #1622 planning (`#flat-t4` 45)

`tddy-session-lifecycle` still depends on `tddy-terminal-rpc`'s implementation (allowlist row `P312`).

**Why deferred:** 45 of the crate's 121 suites, about 28,400 lines with their fixtures, drive the real
terminal service through `terminal_session_service()` and would have to move to wiring parts, which hold
10,000 lines each.

**What closing it would take:** a contract part for `terminal_session.proto` (the generated `LaunchNode`),
the remaining port traits and launch values in `packages/tddy-terminal-rpc/api`,
`TerminalSessionServiceImpl` built in `tddy-daemon` (`session_room_roster` uses it too), and the suites in
new wiring parts.
