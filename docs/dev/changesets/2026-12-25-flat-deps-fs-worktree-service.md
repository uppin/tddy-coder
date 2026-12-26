# 2026-12-25 — Worktree-service, host-service, tool-engine and session-files take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-worktree-service` (stack `fs-contract`, 8 of 10)
**PR:** `#1383` (`#flat-deps` 13/15)
**Snapshot mode:** full

## Summary

Cuts four deep → deep edges to `tddy-fs` without changing behaviour. `tddy-worktree-service`, `tddy-host-service`,
`tddy-tool-engine` and `tddy-session-files` depend on `tddy-fs-contract` (their tests on `tddy-fs-testing`) and build
no filesystem: the caller passes the port. The port is described in
[`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs` convenience forms are deleted** and the `_on` forms stay. Functions that had no `_on` form gained an
  `fs` parameter; `execute_tool` takes the port first.
- **Long-lived values hold `Arc<dyn Fs>`**: `WorktreeServiceImpl`, `RemoteGitServiceImpl`, `HostServiceImpl`,
  `FileHostRegistry`, `FileHostKeypair`, `FileHostDesktopTargetStore`, `HostKeyPins`, `SubprocessHostToolingProbe`,
  `SpawnedHostUserFiles`, `WellKnownAgentSockets`, `LocalShell`, `StartLedger` and `ContextSyncer`.
- **`test_util` of `tddy-host-service` and `tddy-worktree-service`** is compiled into the library, so it writes the
  test configuration into `tddy_fs_mem::MemFs` (a library, not test support).
- **`git_argv` of the remote-git service** computes the argv and the target user only, which is all its callers
  read; the git child's environment is built where the child is spawned.
- `ModelRegistryStore` hands its filesystem to `EngineToolDispatcher`, so the tool engine reads through the same port
  as the store.
- **New modules**, so that two files over the length budget do not grow:
  `tddy-host-service/src/ssh_agent/candidate_preference.rs` and `tddy-daemon/src/runtime/mount_host/host_readers.rs`.
- **Rows deleted:** `P475`, `P523`, `P559`, `P575`, from `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 541 | 537 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 23 | 19 |

| File (production lines) | Before | After |
| --- | --- | --- |
| `tddy-session-files/src/context_files.rs` | 537 | 482 |
| `tddy-session-files/src/host_documents.rs` | 552 | 494 |
| `tddy-worktree-service/src/worktree_files.rs` | 504 | 477 |
| `tddy-host-service/src/ssh_agent.rs` | 612 | 579 |
| `tddy-daemon/src/runtime/mount_host.rs` | 557 | 552 |

## Code issues and backlog

- **Closed:** `oversized-file-context-files.md` (final: 482 production lines) and `oversized-file-host-documents.md`
  (final: 494) in `packages/tddy-session-files/docs/code-issues/`.
- **Resolved backlog entry:** `2026-11-28-host-documents-rs-over-the-file-length-budget` (same measurement).
- Files already over the budget that grew by five lines or fewer:
  [todo](../todo/2026-12-26-fs-port-threading-worktree-service-oversized-files.md).

## Left open

- `packages/tddy-host-service` and `packages/tddy-tool-engine` are over 10,000 lines; the split stays with
  [`flat-dependencies-split-order`](../todo/2026-12-25-flat-dependencies-split-order.md).
