# 2026-12-18 — Environment and explicit session-file resolution in tddy-tools

**Type:** Bug Fix

`#session-isolation` 1/5 ([#1242](https://github.com/uppin/tddy-coder/pull/1242)).

`tddy-tools` now resolves its session in order: `--socket` → `--session-file` → session-naming environment variables (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`, trimmed non-empty) → legacy `.tddy/session.json` upward walk.

- **`tddy-agent-backend`**: added `SESSION_POINTER_FILENAME`, `read_session_pointer`, and `read_session_pointer_on` in `src/session_pointer.rs` ([entry](../../../packages/tddy-agent-backend/docs/changesets/2026-12-18-env-session-source.md)).
- **`tddy-tools`**: added `resolve_session_with_file` and `resolve_current_session_with_file` in `src/session_source.rs` with env-first and explicit-file precedence ([entry](../../../packages/tddy-tools/docs/changesets/2026-12-18-env-session-source.md)).
- **`tddy-tools-cli`**: added global `--session-file <PATH>` in `src/main.rs`, binary acceptance tests in `tests/session_source_env.rs`, and scrubbed inherited `TDDY_*` env vars (plus temp cwd in `git_ssh_cli.rs`) across 14 existing integration test files ([entry](../../../packages/tddy-tools-cli/docs/changesets/2026-12-18-env-session-source.md)).
- Product changelog: [docs/ft/daemon/changelog/2026-12-18-env-session-source.md](../../ft/daemon/changelog/2026-12-18-env-session-source.md).
