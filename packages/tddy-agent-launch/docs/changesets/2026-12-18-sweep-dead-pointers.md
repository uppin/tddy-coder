# 2026-12-18 — Dead-owner session pointer sweep

**Type:** Bug Fix

`#session-isolation` 2/5 ([#1244](https://github.com/uppin/tddy-coder/pull/1244)).

- `session_pointer_sweep.rs`: added `StalePointerSweepReport`, `sweep_stale_session_pointers`, and `sweep_stale_session_pointers_on` scanning `<tddy_data_dir>/sessions/*/session.json`, `<tddy_data_dir>/sessions/*/context/session.json`, and `<tddy_data_dir>/headless/*/session.json` (`SESSION_POINTER_FILENAME`) via `tddy_fs::Fs`. Removes only pointers owned by a dead process on this host; preserves live, remote-host, ownerless, and unparseable/unreadable files with warnings and continues scanning remaining entries.
- `lib.rs`: exported `pub mod session_pointer_sweep;`.
- Docs: [module-layout.md](../module-layout.md). Tests: `tests/session_pointer_sweep.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-sweep-dead-pointers.md).
