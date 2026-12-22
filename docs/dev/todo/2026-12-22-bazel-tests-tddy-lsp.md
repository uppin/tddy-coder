# 2026-12-22 — Bazel: `tddy-lsp` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 5/11 (PR #1296, `feature/bazel-rust/runtime-libs`)

## Why it was deferred

`tddy-lsp` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-lsp`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-lsp/tests/apply_edit_capture.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/bind_target_document_sync_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/client_roundtrip_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/fake_lsp_busy_modes_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/notification_observation_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/registry_reuse_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/request_abandon_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/server_body_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/server_start_failure_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/spawn_observer_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/warm_host_document_sync_test.rs` | runs a workspace binary |
| `packages/tddy-lsp/tests/workspace_configuration_test.rs` | runs a workspace binary |

`bazel/acceptance/runtime-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — add the binary as `data` and resolve it through runfiles instead of the cargo target dir / `CARGO_BIN_EXE_*`.
