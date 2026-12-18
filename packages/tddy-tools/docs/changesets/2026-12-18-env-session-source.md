# 2026-12-18 — Environment-first and explicit `--session-file` session resolution

**Type:** Bug Fix

`#session-isolation` 1/5 ([#1242](https://github.com/uppin/tddy-coder/pull/1242)).

- `session_source.rs`: added `resolve_session_with_file` and `resolve_current_session_with_file` (with `resolve_session` / `resolve_current_session` delegating with `None`), resolving in order `--socket` → `--session-file` → session-naming environment variables (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`, trimmed non-empty) → legacy `.tddy/session.json` upward walk.
- Explicit `--session-file` reads that exact file via `read_session_pointer` and returns `SessionNotFound::UnreadablePointer` when missing, unreadable, invalid JSON, or owned by a dead process / missing socket on this host.
- Environment resolution returns `SessionSource::Env` immediately without touching the filesystem, populating `socket` from `TDDY_SOCKET` and `session_dir` from `TDDY_SESSION_DIR` when non-empty after trimming, and leaving `repo_dir`, `remote`, and `notify` empty.
- Docs: [session-resolution.md](../session-resolution.md), [README.md](../../README.md). Tests: `tests/session_source_unit.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-env-session-source.md).
