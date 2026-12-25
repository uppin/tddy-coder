# Changeset: Flat-dependencies split PR 2 — cut the 3 library/contract I/O edges

**Date**: 2026-12-25
**Status**: 🚧 In Progress (Draft PR — Step 6e STOP for operator acceptance-test review)
**Type**: Refactor (architecture — flat-dependency prerequisite)
**Complexity**: 3 — 3 remaining forbidden library/contract → deep_module edges cut (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`), including mechanical extraction of `tddy-fs-testing`
**Snapshot mode:** full
**Branch**: `feature/flat-deps/cut-library-io-edges` · **Base**: `master`

## Prerequisites

- Lands **before** `#1357` (`feature/bazel-rust-3/flat-dependencies-policy`) and **before** wave-3 (`#1340`–`#1348`) rebases onto `master` (operator landing order: `#1358` + this PR → `#1357` → wave-3 rebase).
- Runs in parallel with Split PR 1 (`#1358`, `feature/flat-deps/cut-test-support-edges`): zero overlapping files except `bazel/python_test.bzl`, which is byte-for-byte identical to `#1357`'s version so rebases merge cleanly.
- Shrunk from 7 edges to **3 edges** by the operator's 2026-12-25 decision to reclassify `tddy-log`, `tddy-graph`, `tddy-usage`, and `tddy-process-capture` as `deep_module`s in `#1357`.
- **Step 2b (`docs/dev/todo/` & `packages/*/docs/code-issues/`):** No claimed code issues or blocking TODOs touch `tddy-limits`, `tddy-workflow`, `tddy-rpc`, or `tddy-metrics`.

## Flat-dependency classification & edges

Per `#1357`'s flat-dependency policy (`docs/dev/guides/flat-dependencies.md`, planning rules 1, 2, 6, 10 and 11; after the operator's 2026-12-25 reclassifications):

| Package | Class (`crates.json` in `#1357`) | Role in this PR |
|---|---|---|
| `tddy-fs-testing` (`packages/tddy-fs-testing`, new crate) | `library_for_tests` (`testonly = True` in `#1357`) | Hosts pure textual/AST fs-port checks (`direct_disk_io_in`, `production_code_in`) moved out of `tddy-fs::testing`, with zero workspace deps |
| `tddy-limits` | `library` | Switches `tests/fs_port.rs` to `tddy-fs-testing`, cutting `tddy-limits` → `tddy-fs` (T) |
| `tddy-workflow` | `contract` | Moves file-reading functions of `artifact_paths.rs` to `tddy-session-store` (`deep_module`) and `tests/fs_port.rs` to `tddy-fs-testing`, cutting `tddy-workflow` → `tddy-fs` (P + T) |
| `tddy-rpc` | `library` | Defines pure `RpcCallRecorder` trait + `RpcCall` + listener names; `InstrumentedRpcService` takes `Arc<dyn RpcCallRecorder>`, cutting `tddy-rpc` → `tddy-metrics` (P) |
| `tddy-metrics` | `deep_module` | Implements `tddy_rpc::RpcCallRecorder` for `DaemonMetrics` (`deep_module` → `library` is permitted!) |
| `tddy-session-store` | `deep_module` | Receives the file-reading helpers moved from `tddy-workflow::artifact_paths` (`tddy-session-store` already depends on `tddy-workflow`) |
| `tddy-fs` | `deep_module` | Drops `testing::direct_disk_io_in` / `production_code_in` (cannot re-export a `library_for_tests` from a `deep_module`); `MemFs` stays in `tddy-fs` |

- **Edges cut (the final 3 of 15 remaining forbidden "no row may hold" edges):**
  1. `tddy-limits` (`library`) → `tddy-fs` (`deep_module`) — test-only (`tests/fs_port.rs`)
  2. `tddy-workflow` (`contract`) → `tddy-fs` (`deep_module`) — production (`src/artifact_paths.rs`) + test (`tests/fs_port.rs`)
  3. `tddy-rpc` (`library`) → `tddy-metrics` (`deep_module`) — production (`src/instrumented.rs`)
- **Confirmations (rule 1):** This PR cuts all 3 remaining forbidden library/contract → deep edges (dropping production library/contract → deep edges from 2 to **0**), adds **no** deep → deep edge, and adds **no** allowlist row (this PR lands before `#1357`; when `#1357` rebases onto this PR, `#1357` registers `tddy-fs-testing` in `crates.json` and `FLAT_DEPENDENCY_PACKAGES` and removes any `T` rows that `tddy-fs-testing` clears — e.g., crates that only dev-depended on `tddy-fs` for `tests/fs_port.rs`!).
- **Size (rule 10):** Pure refactoring / extraction (`tddy-limits`, `tddy-workflow`, `tddy-rpc`, `tddy-metrics`, `tddy-session-store`, `tddy-fs` are all well under 10,000 lines; treatment `none`).

## Responsibility

- Cut all 3 library/contract → deep_module edges (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`) in both `Cargo.toml` and `BUILD.bazel`.
- Pin all 3 cuts with `//tools/flat-dependencies-cuts/libraries:library_io_cuts_test` (using `bazel/python_test.bzl`, byte-for-byte identical to `#1357`'s).
- Keep Cargo CI and scoped Bazel acceptance tests 100% green.

## Boundaries

- Standalone off `master` (not in `gh stack #1349`; lands before `#1357`).
- Does **not** cut the 12 test-support / test-kit edges (`#1358` owns those).
- Does **not** modify `tools/flat-dependencies/*` (`#1357` owns those).
- Adds **no external dependencies** (`tddy-fs-testing` is an internal workspace crate with zero third-party deps beyond `std`).

## Draft PR contract (Red)

- `bazel/python_test.bzl` (identical byte-for-byte to `#1357`'s)
- `tools/flat-dependencies-cuts/libraries/BUILD.bazel` + `library_io_cuts_test.py` (3 failing tests, one per edge, naming from-crate, to-crate, and exact Cargo/Bazel section)
- This changeset (`docs/dev/1-WIP/2026-12-25-flat-deps-cut-library-io-edges.md`)
- Verified RED on udoo via `bazel test --test_output=errors //tools/flat-dependencies-cuts/libraries:library_io_cuts_test` (3/3 fail for the right reason).
- **STOP at Step 6e** for operator acceptance-test review before `/green`!

## Green steps

1. [ ] **Edge 1 (`tddy-limits` → `tddy-fs`, T):**
   - Create internal `library_for_tests` crate `packages/tddy-fs-testing/` (`Cargo.toml`, `BUILD.bazel`, `README.md` declaring class `library_for_tests`, `src/lib.rs`) holding `direct_disk_io_in` and `production_code_in` moved out of `packages/tddy-fs/src/testing.rs` (zero dependency on `tddy-fs`). Register `packages/tddy-fs-testing` in root `Cargo.toml` `members` and root `BUILD.bazel` `_ON_BAZEL`.
   - Note: `tddy-fs` cannot re-export `tddy-fs-testing` (a `deep_module` may not depend on a `library_for_tests`). Mechanically update the ~84 workspace `tests/fs_port.rs` callers to import `tddy_fs_testing::{direct_disk_io_in, production_code_in}` (keeping `tddy-fs` `features = ["testing"]` only where `MemFs` is used).
   - Remove `tddy-fs` from `packages/tddy-limits/{Cargo.toml,BUILD.bazel}` and add `tddy-fs-testing` to its `[dev-dependencies]` / `dev_deps`.
2. [ ] **Edge 2 (`tddy-workflow` → `tddy-fs`, P + T):**
   - Move the file-reading helpers of `packages/tddy-workflow/src/artifact_paths.rs` (`*_on(&dyn Fs)`, `DiskFs` wrappers) to `packages/tddy-session-store` (a `deep_module` that already depends on `tddy-workflow`), keeping pure path-layout functions in `tddy-workflow`.
   - Update callers of those file-reading helpers across workspace crates.
   - Switch `packages/tddy-workflow/tests/fs_port.rs` to `tddy-fs-testing` and remove `tddy-fs` from `packages/tddy-workflow/{Cargo.toml,BUILD.bazel}` (both `[dependencies]` and `[dev-dependencies]`).
3. [ ] **Edge 3 (`tddy-rpc` → `tddy-metrics`, P):**
   - Invert the dependency: define a pure `RpcCallRecorder` trait, `RpcCall` value type, and listener-name constants in `packages/tddy-rpc/src/instrumented.rs`; update `InstrumentedRpcService` to accept `Arc<dyn RpcCallRecorder>`.
   - Implement `tddy_rpc::RpcCallRecorder` for `DaemonMetrics` in `packages/tddy-metrics` (`deep_module` → `library` is permitted!).
   - Update wiring call sites (e.g., `tddy-daemon`) to pass `Arc<DaemonMetrics>` as `Arc<dyn RpcCallRecorder>`, and remove `tddy-metrics` from `packages/tddy-rpc/{Cargo.toml,BUILD.bazel}`.
4. [ ] **Verify:** Run `bazel test //tools/flat-dependencies-cuts/libraries:library_io_cuts_test` (3/3 pass), scoped Bazel acceptance lists (`tddy-fs-testing`, `tddy-limits`, `tddy-workflow`, `tddy-rpc`, `tddy-metrics`, `tddy-session-store`, `tddy-fs`), and push for full Cargo CI.

## TODO

- [x] Create changeset (this document)
- [x] Create failing pin test (`tools/flat-dependencies-cuts/libraries/library_io_cuts_test.py`) + `bazel/python_test.bzl`
- [x] Run pin test on udoo and verify all 3 assertions fail for the right reason
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE)
- [ ] TDD Green — Green steps 1–4
- [ ] Validate & wrap (`/validate-changes` → `/pr-wrap`)
