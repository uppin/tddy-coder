# 2026-12-25 — Six more crates take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-changeset-crates` (stack `fs-contract`, 4 of 10)
**PR:** `#1379` (`#flat-deps` 9/15)
**Snapshot mode:** full

## Summary

Cuts six deep → deep edges to `tddy-fs` without changing behaviour. `tddy-changeset`, `tddy-session-actions`,
`tddy-session-catalog`, `tddy-session-worktree`, `tddy-toolcall` and `tddy-zed-extensions` depend on
`tddy-fs-contract` (their tests on `tddy-fs-testing`) and build no filesystem: the caller passes the port. The port is
described in [`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs`-defaulting forms are deleted** (`read_changeset`, `read_agent_activity`,
  `invoke_action_in_session_dir`, `open_and_populate`, …): the `_on` forms stay under their names. Functions that had
  no `_on` form (the persisted session stack, session-worktree setup, the toolcall listener, session-action jobs,
  rename) take the port as a parameter, after `git` where they take one.
- `SessionWorkQueues::new` and `SessionWorkQueueFiles::new` are gone (`with_fs`); `WorkQueueStore` takes the port
  through `with_fs`, and so do the work-queue fixtures.
- `tddy-app-debug`'s `SessionsDirSource` and `tddy-screen-sharing`'s `ScreenSharingServiceImpl` take `Arc<dyn Fs>` from
  the wiring (new `tddy-fs-contract` dependency). `PopulateCatalogTask` has an `fs` field.
- Callers that keep a `tddy-fs` row pass `DiskFs` until their own node.
- **`tddy-work-queue` takes the port too.** The dead-edge node (`#flat-deps 3/15`) removed its `tddy-fs` row, so it
  depends on `tddy-fs-contract`: a session's stack is named as `SessionWorkQueue { fs, session_dir }` (`Path` and
  `PathBuf` are no longer a `WorkQueueHome`), and `assemble_views` and `assemble_views_through_inbox` take the port.
- **New modules**, so that no file over the length budget grows by more than five lines:
  `changeset/work_queue/session_stack.rs`, `tddy-session-worktree/src/persisted_integration_base.rs` and
  `toolcall/log_file.rs`. Public paths are unchanged.
- **Rows deleted:** `P431`, `P513`, `P520`, `P544`, `P562`, `P578`, from `tools/flat-dependencies/allowlist.json` and
  `MAY_STAY`.
- **Two test races removed.** The `gh` stubs of `tddy-toolcall` are written by `write_executable_script`
  (`tddy-toolcall` takes `tddy-testing-commons` as a dev-dependency): a sibling test's fork could inherit the write fd,
  and the exec then failed with "Text file busy". `log_config_acceptance` mutes the `serial_test` target: the threads
  waiting for its lock logged into the buffer the fan-out test reads.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 528 | 522 |
| `T` rows | 53 | 53 |
| Deep fan-in of `tddy-fs` | 48 | 42 |

| File (production lines) | Before | With the port | After |
| --- | --- | --- | --- |
| `changeset/work_queue.rs` | 538 | 554 | 397 |
| `tddy-session-worktree/src/worktree.rs` | 593 | 610 | 558 |
| `toolcall/listener.rs` | 875 | 890 | 869 |

`changeset/work_queue.rs` is under the budget, which closes its `oversized-file` record (538 at detection).

## Left open

- Files over the budget that grew by five lines or fewer:
  [the backlog](../todo/2026-12-26-fs-port-threading-changeset-crates-oversized-files.md).
- [`tddy-room-testkit`'s test target has no test dependencies on Bazel](../todo/2026-12-26-room-testkit-test-target-has-no-test-deps.md).
