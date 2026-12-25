# Changeset: Flat-dependencies split PR 2 — cut the 3 library/contract I/O edges

**Date**: 2026-12-25
**Status**: 🚧 In Progress (Draft PR — Step 6e STOP for operator acceptance-test review)
**Type**: Refactor (architecture — flat-dependency prerequisite)
**Complexity**: 3 — 3 remaining forbidden library/contract → deep_module edges cut (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`), including mechanical extraction of `tddy-fs-testing`
**Snapshot mode:** full
**Branch**: `feature/flat-deps/cut-library-io-edges` · **Base**: `master`

## Prerequisites

- Lands **before** `#1357` (`feature/bazel-rust-3/flat-dependencies-policy`) and **before** wave-3 (`#1340`–`#1348`) rebases onto `master` (operator landing order: `#1358` + this PR → `#1357` → wave-3 rebase).
- **Lands after Split PR 1** (`#1358`, `feature/flat-deps/cut-test-support-edges`): when `#1358` has merged, this PR rebases onto `master`, re-runs its pin test and the scoped acceptance lists, and only then leaves draft. The two **do overlap**: the `tddy-fs-testing` rename here edits every `tests/fs_port.rs` (including `packages/tddy-acp-stub/tests/fs_port.rs`, which `#1358` deletes) and drops `features = ["testing"]` from 85 manifests, among them those of `tddy-testing-commons`, `tddy-acp-stub`, `tddy-model-registry`, `tddy-sandbox-darwin`, `tddy-vm` and `tddy-connectrpc`, which `#1358` edits too. Only `bazel/python_test.bzl` is byte-for-byte identical in both (`#1357`'s).
- Shrunk from 7 edges to **3 edges** by the operator's 2026-12-25 decision to reclassify `tddy-log`, `tddy-graph`, `tddy-usage`, and `tddy-process-capture` as `deep_module`s in `#1357`.
- **Step 2b (`docs/dev/todo/` & `packages/*/docs/code-issues/`):** No claimed code issues or blocking TODOs touch `tddy-limits`, `tddy-workflow`, `tddy-rpc`, or `tddy-metrics`.

## Flat-dependency classification & edges

Per `#1357`'s flat-dependency policy (`docs/dev/guides/flat-dependencies.md`, planning rules 1, 2, 6, 10 and 11; after the operator's 2026-12-25 reclassifications):

| Package | Class (`crates.json` in `#1357`) | Role in this PR |
|---|---|---|
| `tddy-fs-testing` (`packages/tddy-fs-testing`, new crate) | `library_for_tests` (`testonly = True` in `#1357`) | Hosts pure textual/AST fs-port checks (`direct_disk_io_in`, `production_code_in`) moved out of `tddy-fs::testing`, with zero workspace deps |
| `tddy-limits` | `library` | Switches `tests/fs_port.rs` to `tddy-fs-testing`, cutting `tddy-limits` → `tddy-fs` (T) |
| `tddy-workflow` | `contract` | Keeps only the pure part of `artifact_paths.rs` — the path functions, the ordered candidate paths of an artifact, and the filter-and-sort of attachment entries — and deletes the readers (`resolve_existing_session_artifact[_on]`, `read_session_artifact_utf8[_on]`, `read_session_artifact_utf8_or_placeholder`, `list_session_attachments[_on]`); `tests/fs_port.rs` switches to `tddy-fs-testing`. Cuts `tddy-workflow` → `tddy-fs` (P + T) |
| `tddy-rpc` | `library` | Defines pure `RpcCallRecorder` trait + `RpcCall` + listener names; `InstrumentedRpcService` takes `Arc<dyn RpcCallRecorder>`, cutting `tddy-rpc` → `tddy-metrics` (P) |
| `tddy-metrics` | `deep_module` | Implements `tddy_rpc::RpcCallRecorder` for `DaemonMetrics` (`deep_module` → `library` is permitted!) |
| `tddy-fs` | `deep_module` | Drops `testing::direct_disk_io_in` / `production_code_in` (cannot re-export a `library_for_tests` from a `deep_module`) **and the `testing` feature, which gated only that module** (`MemFs` was never behind it); gains two port helpers, `first_existing_file(&dyn Fs, candidates)` and `regular_files_in(&dyn Fs, dir)`, so callers read the session's files through their own `Fs` without copying loops |
| `tddy-session-files` | `deep_module` | Hosts `list_session_attachments_on(&dyn Fs, dir)` (and the `DiskFs` form) over `tddy_fs::regular_files_in` and `tddy_workflow::session_attachments_from`; it already re-exports the listing today, so its own callers do not change |
| `tddy-workflow-recipes`, `tddy-presenter`, `tddy-agent-launch`, `tddy-daemon-livekit`, `tddy-core`, `tddy-integration-tests` | `deep_module` (last: `wiring_tests_only`) | Callers of the deleted readers; each reads through its own `Fs` (rows below) |

- **Edges cut (the final 3 of 15 remaining forbidden "no row may hold" edges):**
  1. `tddy-limits` (`library`) → `tddy-fs` (`deep_module`) — test-only (`tests/fs_port.rs`)
  2. `tddy-workflow` (`contract`) → `tddy-fs` (`deep_module`) — production (`src/artifact_paths.rs`) + test (`tests/fs_port.rs`)
  3. `tddy-rpc` (`library`) → `tddy-metrics` (`deep_module`) — production (`src/instrumented.rs`)
- **Callers of the deleted readers, and why no row is added** (measured 2026-12-25 against `#1357` at `0abba44043`; the allowlist only shrinks):

  | Caller | Uses | Reads through | Row it already has |
  |---|---|---|---|
  | `tddy-workflow-recipes` (7 sites: `bugfix`, `tdd`, `tdd_small`, their hooks) | resolve / read | its `Fs` (the `_on` sites already take one; the rest pass `DiskFs`), `tddy_fs::first_existing_file` over `tddy_workflow::session_artifact_candidates` | `→ tddy-fs` `P573` |
  | `tddy-presenter` (`presenter_test_recipe.rs`) | read | the same | `→ tddy-fs` `P489` |
  | `tddy-agent-launch` (`remote_attachments.rs`, `session_coordinate_handlers.rs`) | list | `tddy_session_files::session_attachments::list_session_attachments` | `→ tddy-session-files` `P28` |
  | `tddy-daemon-livekit` (`checkout_measurement.rs`) | list | `tddy_workflow::session_attachments_from(tddy_fs::regular_files_in(…))` | `→ tddy-fs` `P458` |
  | `tddy-session-files` | list (hosts it) | `tddy_fs::regular_files_in` | `→ tddy-fs` `P523` |
  | `tddy-core` | only `pub use` of the three readers, which no crate imports through it | — the re-exports are deleted | — |
  | `tddy-integration-tests` | resolve / read | `DiskFs` | wiring (tests only) |

  Moving the readers to `tddy-session-store` instead (the first plan) would have added rows for `tddy-workflow-recipes`, `tddy-agent-launch`, `tddy-daemon-livekit` and `tddy-session-files`, none of which depends on it.
- **Confirmations (rule 1):** This PR cuts all 3 remaining forbidden library/contract → deep edges (dropping production library/contract → deep edges from 2 to **0**), adds **no** deep → deep edge that lacks a row (table above; the one new deep → deep use, `tddy-agent-launch` → `tddy-session-files`, has `P28`), and adds **no** allowlist row (this PR lands before `#1357`; when `#1357` rebases onto this PR, `#1357` registers `tddy-fs-testing` in `crates.json` and `FLAT_DEPENDENCY_PACKAGES` and removes any `T` rows that `tddy-fs-testing` clears — e.g., crates that only dev-depended on `tddy-fs` for `tests/fs_port.rs`!).
- **Size (rule 10):** Pure refactoring / extraction (`tddy-limits`, `tddy-workflow`, `tddy-rpc`, `tddy-metrics`, `tddy-fs`, `tddy-session-files`, `tddy-workflow-recipes`, `tddy-presenter`, `tddy-agent-launch`, `tddy-daemon-livekit` are all well under 10,000 production lines except `tddy-agent-launch` (34,709, over the limit, a few lines added — its split order is in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`); treatment `none`).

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
   - Note: `tddy-fs` cannot re-export `tddy-fs-testing` (a `deep_module` may not depend on a `library_for_tests`). Mechanically update the ~84 workspace `tests/fs_port.rs` callers to import `tddy_fs_testing::{direct_disk_io_in, production_code_in}`, each adding `tddy-fs-testing` to its `[dev-dependencies]` / `dev_deps`.
   - **Drop the `testing` feature everywhere:** it gated only `pub mod testing` (`packages/tddy-fs/src/lib.rs:13`), and `MemFs` is not behind it. Delete `testing = []` and its comment from `[features]` in `packages/tddy-fs/Cargo.toml`, `"testing"` from `crate_features` in `packages/tddy-fs/BUILD.bazel` and from its self dev-dependency (`features = ["tokio", "testing"]` → `["tokio"]`), and the `"testing"` element from the `tddy-fs` entry of the other 84 manifests (an entry left with `features = []` loses the key; one that also lists `tokio` keeps it). A crate whose `tddy-fs` dev-dependency was only for `tests/fs_port.rs` drops it.
   - Remove `tddy-fs` from `packages/tddy-limits/{Cargo.toml,BUILD.bazel}` and add `tddy-fs-testing` to its `[dev-dependencies]` / `dev_deps`.
2. [ ] **Edge 2 (`tddy-workflow` → `tddy-fs`, P + T)** — the readers are deleted; callers read through their own `Fs` using `tddy-workflow`'s path functions:
   - In `packages/tddy-workflow/src/artifact_paths.rs` keep the path functions and add two pure ones: `session_artifact_candidates(session_dir, basename) -> Vec<PathBuf>` — `artifacts/<basename>`, then the legacy `<sessions>/<uuid>/<basename>` found by walking up to the first ancestor whose parent is `sessions`, then `<session_dir>/<basename>`, the order `resolve_existing_session_artifact_on` tries today (path arithmetic only: the walk never touched the disk except for the final `is_file`) — and `session_attachments_from(entries) -> Vec<SessionAttachmentFile>`, which keeps regular files, takes the basename and sorts. `SessionAttachmentFile` and `SESSION_ARTIFACT_READ_PLACEHOLDER` stay. Delete `artifact_at_sessions_uuid_root`, `resolve_existing_session_artifact[_on]`, `read_session_artifact_utf8[_on]`, `read_session_artifact_utf8_or_placeholder` (no caller) and `list_session_attachments[_on]`.
   - In `tddy-fs` add `first_existing_file(fs: &dyn Fs, candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf>` and `regular_files_in(fs: &dyn Fs, dir: &Path) -> Vec<(PathBuf, u64)>` (empty when the directory is missing, following links as `metadata_follow` does now), carrying the `log` lines the readers had.
   - `tddy-session-files` defines `list_session_attachments_on(&dyn Fs, dir)` and `list_session_attachments(dir)` (`DiskFs`) in `session_attachments.rs` in place of its `pub use` from `tddy-workflow`; `session_context_docs.rs` and its tests keep calling it.
   - Switch the callers (table above): `tddy-workflow-recipes` gets one private helper over `first_existing_file` for its 7 sites; `tddy-presenter`'s one site and `tddy-integration-tests` call `first_existing_file` directly; `tddy-agent-launch` imports the listing from `tddy_session_files`; `tddy-daemon-livekit` composes `session_attachments_from(regular_files_in(…))`. Delete the three reader names from `tddy-core`'s `pub use tddy_workflow::{…}` (`packages/tddy-core/src/lib.rs:27`–`29`).
   - Move the readers' tests with them: the resolution-order cases become unit tests of `session_artifact_candidates` (pure) in `tddy-workflow` plus `first_existing_file` over `MemFs` in `tddy-fs`; the listing cases go to `tddy-session-files` over `MemFs`.
   - Switch `packages/tddy-workflow/tests/fs_port.rs` to `tddy-fs-testing` and remove `tddy-fs` from `packages/tddy-workflow/{Cargo.toml,BUILD.bazel}` (both `[dependencies]` and `[dev-dependencies]`).
3. [ ] **Edge 3 (`tddy-rpc` → `tddy-metrics`, P):**
   - Invert the dependency: define a pure `RpcCallRecorder` trait, `RpcCall` value type, and listener-name constants in `packages/tddy-rpc/src/instrumented.rs`; update `InstrumentedRpcService` to accept `Arc<dyn RpcCallRecorder>`.
   - Implement `tddy_rpc::RpcCallRecorder` for `DaemonMetrics` in `packages/tddy-metrics` (`deep_module` → `library` is permitted!).
   - Update wiring call sites (e.g., `tddy-daemon`) to pass `Arc<DaemonMetrics>` as `Arc<dyn RpcCallRecorder>`, and remove `tddy-metrics` from `packages/tddy-rpc/{Cargo.toml,BUILD.bazel}`.
4. [ ] **Verify (after rebasing onto `master` with `#1358` merged):** Run `bazel test //tools/flat-dependencies-cuts/libraries:library_io_cuts_test` (3/3 pass), the scoped Bazel acceptance lists of `tddy-fs-testing`, `tddy-limits`, `tddy-workflow`, `tddy-rpc`, `tddy-metrics`, `tddy-fs`, `tddy-session-files`, `tddy-workflow-recipes`, `tddy-presenter`, `tddy-agent-launch`, `tddy-daemon-livekit`, `tddy-core`, and every crate whose manifest lost the `testing` feature, and push for full Cargo CI.

## TODO

- [x] Create changeset (this document)
- [x] Create failing pin test (`tools/flat-dependencies-cuts/libraries/library_io_cuts_test.py`) + `bazel/python_test.bzl`
- [x] Run pin test on udoo and verify all 3 assertions fail for the right reason
- [x] Plan revised 2026-12-25 after review: the readers are deleted and callers read through their own `Fs` (no new rows; the session-store move would have added four); the empty `testing` feature of `tddy-fs` is dropped everywhere; lands after `#1358`, rebasing onto `master`, and the overlap is stated
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE)
- [ ] TDD Green — Green steps 1–4
- [ ] Validate & wrap (`/validate-changes` → `/pr-wrap`)
