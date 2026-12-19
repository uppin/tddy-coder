# 2026-12-15 — Startup refusal reasons land in `tddy-tools.mcp.log`

When `tddy-tools` refuses to start — an unreadable or dead-owner session pointer, invalid CLI
arguments, a missing subcommand, or a `run()` / `--mcp` startup failure such as malformed
`TDDY_SUBAGENTS_JSON` — the exact reason is written to `TDDY_TOOLS_LOG_FILE` (log target
`tddy_tools::startup`) before the process exits, and printed once to stderr. Operators and agents
inspecting `<session-dir>/egress/tddy-tools.mcp.log` see why the binary refused to start instead of
a silent log paired with `Connection closed`.

Exit codes are unchanged (`1` for pointer and runtime failures, `2` for usage errors and missing
subcommand); `--help` and `--version` exit 0 without logging an error; when `TDDY_TOOLS_LOG_FILE`
is unset, stderr carries the message exactly once with no duplicate line.

- Updated: [Managed Codebase Subagents](../../coder/managed-codebase-subagents.md).
- PR: [#1245](https://github.com/uppin/tddy-coder/pull/1245) (`#session-isolation` 3/5).
