# 2026-12-18 — Session resolution drops the upward .tddy/session.json walk

**Type:** Architecture Change

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `session_source.rs`: removed the legacy `find_session_pointer` fallback; resolution is strictly `--socket`, `--session-file`, then session-naming environment (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`), else `SessionNotFound::Nowhere` naming the three sources. A `.tddy/session.json` in the cwd or an ancestor is ignored everywhere. `UnreadablePointer` now only comes from `--session-file`.
- Docs: [session-resolution.md](../session-resolution.md). Tests: `tests/session_source_unit.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
