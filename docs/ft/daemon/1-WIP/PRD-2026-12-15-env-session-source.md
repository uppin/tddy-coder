# tddy-tools Environment and Explicit Session-File Resolution - PRD

**Date**: 2026-12-15
**PRD Type**: Bug Fix

## Affected Features

- **Primary Feature**: [Claude CLI Session](../claude-cli-session.md) - MCP server and CLI session resolution no longer consults another session's pointer when the environment or `--session-file` already names the session
- **Related Feature 1**: [Managed Codebase Workflow](../../coder/managed-codebase-workflow.md) - Explicit `--session-file` and environment-first resolution
- **Related Feature 2**: [Session Notifications](../session-notifications.md) - `tddy-tools notify` / `rename-session` environment resolution takes precedence over any directory pointer

## Summary

`tddy-tools` resolves its session in this priority order: (1) explicit `--socket <path>`, (2) explicit `--session-file <path>`, (3) session-naming environment variables (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`), and (4) only when none of those is set, the legacy `.tddy/session.json` upward walk (which `#session-isolation` 4/5 subsequently removes once all launchers migrate to `<tddy_home>`).

## Background

During a Tddy Desktop relaunch incident (session `01a242ac`, 2026-12-12), a project-home MCP server (`tddy-tools --mcp`) whose `claude-mcp-config.json` already supplied `TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_REMOTE_DAEMON_URL`, and `TDDY_REMOTE_SESSION_TOKEN` still walked upward from its worktree and hit a parent checkout's stale `.tddy/session.json`, exiting 1 before the MCP handshake ("Connection closed"). Worse, when the parent checkout's pointer was alive, `adopt_session` silently imported the other session's `TDDY_REPO_DIR` and `notify` identity (`TDDY_SESSION_ID`, `TDDY_HOOK_TOKEN`), widening pre-allow permissions and leaking identity across sessions.

Moving session pointers out of repositories into `<tddy_home>` (`#session-isolation` 4/5) also requires `tddy-tools` to accept an explicit `--session-file <path>` flag so per-session wrappers can name their exact pointer file without any filesystem walk.

## Proposed Changes

### What's Changing
- Add `SESSION_POINTER_FILENAME` (`"session.json"`) and `read_session_pointer` / `read_session_pointer_on` in `tddy-agent-backend::session_pointer` to read a single explicit pointer file without directory walking.
- Add global CLI flag `--session-file <PATH>` to `tddy-tools`.
- Change `tddy-tools::session_source` resolution order to: `--socket` → `--session-file` → environment (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`, ignoring blank/whitespace values) → legacy upward pointer walk.
- When resolved from environment, `adopt_session` never imports a foreign pointer's `TDDY_REPO_DIR` or `notify` credentials.
- When resolved from `--session-file`, missing/unreadable/dead-owner/missing-socket files fail loudly with `SessionNotFound::UnreadablePointer` (never silently skipped).

### What's Staying the Same
- Explicit `--socket <path>` remains highest priority and is not pre-checked on disk.
- A pointer file found via `--session-file` or legacy walk whose owner on this host is gone (`OwnerGone`), whose socket is missing (`SocketMissing`), or that is invalid JSON (`Invalid`) remains a fatal refusal.
- Existing `tddy-tools` invocations with no session env and no `--session-file` continue to work via the legacy walk until `#session-isolation` 4/5 migrates all writers to `<tddy_home>`.

## Impact Analysis

### Technical Impact
- `tddy-agent-backend`: add `SESSION_POINTER_FILENAME`, `read_session_pointer`, `read_session_pointer_on`.
- `tddy-tools`: add `resolve_session_with_file` and `resolve_current_session_with_file`, check explicit session file and environment before pointer walk; update unit tests in `tests/session_source_unit.rs`.
- `tddy-tools-cli`: add `--session-file` global arg in `src/main.rs` and pass it to `resolve_current_session_with_file`; add binary acceptance suite `tests/session_source_env.rs`.

### User Impact
- Daemon-launched `tddy-tools --mcp` servers (including project-home and sandboxed sessions) start reliably even if another session left a stale or live `.tddy/session.json` in an ancestor directory.
- Eliminates silent cross-session permission (`TDDY_REPO_DIR`) and notify identity leakage for env-configured `tddy-tools` processes.

## Implementation Plan

1. Add `SESSION_POINTER_FILENAME`, `read_session_pointer`, and `read_session_pointer_on` in `tddy-agent-backend`.
2. Update `tddy-tools::session_source` with `resolve_session_with_file` / `resolve_current_session_with_file` implementing `--socket` → `--session-file` → env → legacy walk.
3. Wire `--session-file` in `tddy-tools-cli/src/main.rs`.
4. Verify with unit tests in `tddy-agent-backend`, `tddy-tools`, and binary acceptance tests in `tddy-tools-cli`.

## Acceptance Criteria

- [ ] `tddy-tools --mcp` with `TDDY_REMOTE_SESSION_ID` + `TDDY_REMOTE_DAEMON_SOCKET` completes MCP `initialize` when an ancestor directory holds a dead-owner or corrupt `.tddy/session.json`
- [ ] `tddy-tools` with session env (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SOCKET`, or `TDDY_SESSION_ID`) does not adopt a live ancestor pointer's `TDDY_REPO_DIR` or `notify` credentials
- [ ] `tddy-tools --session-file <path>` reads and adopts that exact pointer file (and refuses missing, corrupt, dead-owner, or missing-socket files with `UnreadablePointer`) without walking any directory
- [ ] With no `--socket`, no `--session-file`, and no session env, a corrupt or dead-owner pointer still fails loudly with `UnreadablePointer`

## References

### Affected Features (Complete List)
- [Claude CLI Session](../claude-cli-session.md)
- [Managed Codebase Workflow](../../coder/managed-codebase-workflow.md)
- [Session Notifications](../session-notifications.md)

### Related Documentation
- [tddy-tools session resolution](../../../../packages/tddy-tools/docs/session-resolution.md)
- [2026-11-07 session pointer ownership](../../../dev/changesets/2026-11-07-session-pointer-ownership.md)
