# 2026-12-18 — Direct single-file session pointer reader

**Type:** Bug Fix

`#session-isolation` 1/5 ([#1242](https://github.com/uppin/tddy-coder/pull/1242)).

- `session_pointer.rs`: added `SESSION_POINTER_FILENAME` (`"session.json"`), `read_session_pointer`, and `read_session_pointer_on` reading one exact pointer file through `tddy_fs::Fs` without walking ancestor directories (`Ok(None)` on `NotFound`, `Err(SessionPointerError)` on other I/O or JSON parse failure).
- Docs: [README.md](../../README.md), [architecture.md](../architecture.md). Tests: `tests/session_pointer.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-env-session-source.md).
