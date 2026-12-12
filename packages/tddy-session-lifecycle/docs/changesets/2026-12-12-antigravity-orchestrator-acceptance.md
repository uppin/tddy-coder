# 2026-12-12 — Antigravity orchestrator acceptance

**Type:** Feature

`#agy-orchestrator` 4/4 ([#1217](https://github.com/uppin/tddy-coder/pull/1217)).

- Added `tests/antigravity_orchestrator_acceptance.rs`: a project-home `antigravity-cli` session starts and resumes with `--settings <session_dir>/agy-settings.json`, one `--add-dir <overlay>`, no `--append-system-prompt-file`, fail-closed permissions, overlay `mcp_config.json` and `AGENTS.md`, and a `PreToolUse` hook that runs with `--orchestrator-guard`.
- The MCP assertion checks the main's `TDDY_REMOTE_DAEMON_SOCKET` and `TDDY_REMOTE_SESSION_ID`, matching how a Claude main's tools reach the daemon.

See [test-suites.md](../test-suites.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-orchestrator-mode.md).
