# 2026-12-25 — The filesystem port is a contract part, and the lowest nine crates take it from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-contract` (bottom of stack `fs-contract`)
**PR:** `#1371` (`#flat-deps` 1/15)
**Snapshot mode:** full

## Summary

Cuts nine deep → deep edges of the flat-dependency allowlist to `tddy-fs` without changing behaviour. `tddy-agent-skills`,
`tddy-code-analysis`, `tddy-credentials`, `tddy-graph`, `tddy-log`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-task` and
`tddy-usage` no longer build a filesystem: they take `Arc<dyn Fs>` (or `&dyn Fs`, or `AsyncFs`) from their caller. The
port is described in [`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **Contract part `tddy-fs-contract`** (class `contract`): `Fs`, `FsKind`, `FsMetadata`, `first_existing_file`,
  `regular_files_in` and `AsyncFs` (feature `tokio`). `tddy-fs` re-exports them unchanged.
- **Library part `tddy-fs-mem`** (class `library`): `MemFs`, re-exported by `tddy-fs`.
- **`tddy-fs-testing`** gains a disk adapter for tests (a copy of `tddy_fs::DiskFs`, held to it by `tddy-fs`'s conformance
  suite) and `disk_fs()` / `mem_fs()`.
- **`tddy-log`** has no default filesystem: `init_tddy_logger`, `init_tddy_logger_legacy`, `redirect_debug_output` and
  `resolve_log_defaults` take the port, and `set_log_fs` is gone.
- **`tddy-tui`** takes `Arc<dyn Fs>` in `ViewState`, `TuiView`, `run_event_loop` and `run_virtual_tui`.
- **Callers** that keep a `tddy-fs` row pass `Arc::new(tddy_fs::DiskFs)` until their own `#flat-deps` node.
- **Rows deleted:** `P425`, `P437`, `P451`, `P494`, `P550`, `P554`, `P588`, `P589`, `P596`, from
  `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 586 | 577 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 68 | 59 |

## Left open

The files that were already over the file-length budget and grew by the new argument are listed in
[the backlog](../todo/2026-12-25-fs-port-threading-grew-oversized-files.md).
