# 2026-12-25 — The daemon kernel, daemon auth, spawn, telegram, model registry and VM crates take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-daemon-kernel` (stack `fs-contract`, 7 of 10)
**PR:** `#1382` (`#flat-deps` 12/15)
**Snapshot mode:** full

## Summary

Cuts six deep → deep edges to `tddy-fs` without changing behaviour. `tddy-daemon-kernel`, `tddy-daemon-auth`,
`tddy-spawn`, `tddy-telegram`, `tddy-model-registry` and `tddy-vm` depend on `tddy-fs-contract` (their tests on
`tddy-fs-testing`) and build no filesystem: the caller passes the port. The port is described in
[`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs` convenience forms are deleted** and the `_on` forms stay under their names (`DaemonConfig::load_on`,
  `load_users_file_on`, `bind_owner_only_on`, `DaemonSigningKey::load_or_generate_on`, `ModelRegistryStore::open_on`,
  `build_image_on`, …). Functions that had no `_on` form gained an `fs` parameter.
- **Long-lived values hold `Arc<dyn Fs>`**: `AgentToolSockets::new(placement, fs)`, `OsUserShell::new(os_user,
  backend, fs)`, `BackendUserRunner::new(backend, fs)` (which loses `PartialEq`/`Eq`) and
  `FirstLoginEnrolment::new(users, config_path, os_user, fs)`. `spawn_worker_for(choice, fs)` takes it too.
- With the port added, `spawn_pty_via_supervisor` takes the window size as one `(rows, cols)` pair and
  `clone_repo_via_supervisor_with_progress` takes `(git_url, destination)` as one.
- **`tddy-sandbox-runner`'s library takes the port** (`run_sandbox_runner`, `run_exec_plan`,
  `run_workspace_tool_runner`, `connect_sandbox_client`). Its row `P505` stays: the runner binary is its own program
  and builds the filesystem.
- `tddy-terminal-rpc` gains a `tddy-fs-contract` dependency (`PtyRuntime::spawn` takes the port).
  `tddy-vm-testkit` and `tddy-sandbox-testkit`, libraries for tests, take `tddy-fs-testing` as a normal dependency.
- Callers that keep a `tddy-fs` row pass `DiskFs` until their own node.
- **New module**: `tddy-spawn/src/os_user_shell/relay_socket.rs` (the private relay socket), so that
  `os_user_shell.rs`, over the length budget, does not grow.
- **Rows deleted:** `P452`, `P453`, `P487`, `P547`, `P555`, `P567`, from `tools/flat-dependencies/allowlist.json`
  and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 547 | 541 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 29 | 23 |

| File (production lines) | Before | After |
| --- | --- | --- |
| `tddy-daemon-kernel/src/owner_socket.rs` | 519 | 452 |
| `tddy-spawn/src/os_user_shell.rs` | 593 | 554 |
| `tddy-host-service/src/host_tooling.rs` | 544 | 542 |

## Left open

- `owner_socket.rs` is under the length budget; its `oversized-file` record is deleted (final measurement above).
- Seven files already over the budget grew by five lines or fewer:
  [todo](../todo/2026-12-26-fs-port-threading-daemon-kernel-oversized-files.md).
- The `oversized-file` records of the `tddy-vm` files over the budget that this change shrank or grew are in
  `packages/tddy-vm/docs/code-issues/`.
- `tddy-desktop`'s Tauri-dependent modules are first compiled by CI.
