# 2026-12-25 — Nine lower crates take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-lower-crates` (stack `fs-contract`, 2 of 10)
**PR:** `#1376` (`#flat-deps` 6/15)
**Snapshot mode:** full

## Summary

Cuts nine deep → deep edges of the flat-dependency allowlist to `tddy-fs` without changing behaviour. `tddy-actions`,
`tddy-build`, `tddy-credential-sync`, `tddy-git`, `tddy-lsp`, `tddy-metrics-store`, `tddy-sandbox-cgroups`,
`tddy-semantic-index` and `tddy-session-store` no longer build a filesystem: they depend on `tddy-fs-contract` and take
the port from their caller. The port is described in
[`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs` convenience forms are deleted**; the `_on` forms stay. Functions with no `_on` form gained a port
  parameter: `build_list_json`, `build_json`, `BuildTools::load`, `production_embedder`,
  `run_semantic_index_blocking`, `invoke_action_core`, `write_channel_logs`, `schedule_async_log_mirror`,
  `create_worktree_with_retry`, `BspServiceImpl::new`, `build_bsp_service_entry`, `register_catalog_provider`,
  `run_build`, `run_build_list`. `create_session_dir_in` / `_under` are now `..._on`.
- `ProcessToolHost::new(fs)` replaces the unit struct; `a_tool_host(fs)` and `a_tool_host_with_envs_on(fs)` take the
  port in tests; `ExecuteOptions::on(fs)` replaces `Default`; the cgroups `spawn_on` / `spawn_plan_on` take
  `Arc<dyn Fs>`.
- `tddy_session_store::atomic_file` and `tddy_core::atomic_file` are removed: they only re-exported `tddy-fs`. Callers
  name `tddy_fs::write_atomic*`.
- `tddy-bsp` takes the port from its caller and depends on `tddy-fs-contract`.
- **Callers** that keep a `tddy-fs` row pass `tddy_fs::DiskFs` until their own `#flat-deps` node.
- **Rows deleted:** `P412`, `P429`, `P450`, `P470`, `P481`, `P485`, `P496`, `P510`, `P538`, from
  `tools/flat-dependencies/allowlist.json` and `MAY_STAY`. `tddy-supervisor` keeps `P552`: it is its own program, so
  its row is cut by the node that moves program binaries into wiring parts.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 577 | 568 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 59 | 50 |

## Left open

The files that were already over the file-length budget and grew are listed in
[the backlog](../todo/2026-12-26-fs-port-threading-lower-crates-oversized-files.md).
