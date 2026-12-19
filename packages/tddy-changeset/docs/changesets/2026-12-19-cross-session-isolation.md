# 2026-12-19 — Cross-session and cross-project failure isolation

**Type:** Bug Fix

`#session-isolation` 5/5 ([#1247](https://github.com/uppin/tddy-coder/pull/1247)).

- `session_work_queue::drop_old_project_stack_records_on` logs a warning and skips a project whose `stacks/` cannot be removed instead of aborting. Docs: [architecture.md](../architecture.md). Test: `tests/stack_drop_isolation.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-cross-session-isolation.md).
