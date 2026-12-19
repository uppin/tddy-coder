# 2026-12-19 — Cross-session and cross-project failure isolation

**Type:** Bug Fix

`#session-isolation` 5/5 ([#1247](https://github.com/uppin/tddy-coder/pull/1247)).

- `launcher::sweep_headless_dirs_on` logs a warning and skips a headless conversation it cannot read or remove instead of aborting the sweep. Docs: [architecture.md](../architecture.md). Test: `tests/headless_sweep_isolation.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-cross-session-isolation.md).
