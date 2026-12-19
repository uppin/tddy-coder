# 2026-12-19 — Cross-session and cross-project failure isolation

**Type:** Bug Fix

`#session-isolation` 5/5 ([#1247](https://github.com/uppin/tddy-coder/pull/1247)).

- **`tddy-coding-subagent`**: `launcher::sweep_headless_dirs_on` logs `warn!` and skips a conversation whose owner file cannot be read or whose files or directory cannot be removed; it is not reported as swept and the remaining conversations are still swept. A root `read_dir` error other than `NotFound` still returns `Err` ([entry](../../../packages/tddy-coding-subagent/docs/changesets/2026-12-19-cross-session-isolation.md)).
- **`tddy-changeset`**: `session_work_queue::drop_old_project_stack_records_on` logs `warn!` and skips a project whose `stacks/` cannot be removed; it is not counted and sibling projects are still dropped ([entry](../../../packages/tddy-changeset/docs/changesets/2026-12-19-cross-session-isolation.md)).
- **`tddy-daemon`**: new `tests/session_isolation.rs` (three end-to-end tests over `runtime::build` and the real `tddy-tools` binary), registered in `tests/test_placement.rs`; `tddy-workspace-bins` added to `[dev-dependencies]` ([entry](../../../packages/tddy-daemon/docs/changesets/2026-12-19-cross-session-isolation.md)).
- Product changelog: [docs/ft/daemon/changelog/2026-12-19-cross-session-isolation.md](../../ft/daemon/changelog/2026-12-19-cross-session-isolation.md).
