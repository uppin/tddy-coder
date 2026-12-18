# 2026-12-18 — Environment and explicit `--session-file` resolution for `tddy-tools`

`tddy-tools` (both CLI subcommands and the `--mcp` server) resolves its session from `--socket`, `--session-file`, or session-naming environment variables (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`) before walking upward for `.tddy/session.json`.

This prevents daemon-launched MCP servers and CLI invocations from crashing on a stale ancestor pointer or silently adopting another session's `TDDY_REPO_DIR` or notification credentials, and adds the `--session-file <PATH>` flag for direct pointer lookup.

- Updated: [Claude CLI Session](../claude-cli-session.md), [Session Notifications](../session-notifications.md), [Managed Codebase Workflow](../../coder/managed-codebase-workflow.md).
- PR: [#1242](https://github.com/uppin/tddy-coder/pull/1242) (`#session-isolation` 1/5).
