# 2026-12-25 — Flat-dependencies split PR 2: cut the 3 library/contract I/O edges

**Type:** Architecture (flat-dependency prerequisite)
**Branch:** `feature/flat-deps/cut-library-io-edges` (standalone off `master`)
**PR:** `#1359`
**Snapshot mode:** full

## Summary

Cut all 3 remaining forbidden library/contract → `deep_module` edges (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`) in both Cargo and Bazel, with zero new allowlist rows and zero new external dependencies. Pinned all 3 cuts with `//tools/flat-dependencies-cuts/libraries:library_io_cuts_test`.

## Technical changes

- **Edge 1 (`tddy-limits` → `tddy-fs`, T) + `tddy-fs-testing` extraction + `testing` feature removal:**
  - Created internal `library_for_tests` crate `packages/tddy-fs-testing` (`direct_disk_io_in`, `production_code_in`, `ProductionLine`, zero workspace or runtime dependencies), registered in root `Cargo.toml`, root `BUILD.bazel` (`_ON_BAZEL`), and `bazel/acceptance/bootstrap.txt`.
  - Removed `packages/tddy-fs/src/testing.rs` and `tddy-fs`'s empty `testing` feature from `packages/tddy-fs/{Cargo.toml,BUILD.bazel,src/lib.rs}` and all 84 other crate manifests across the workspace.
  - Migrated all 83 `tests/fs_port.rs` files and 6 `tests/user_session_spawn_guard.rs` files from `tddy_fs::testing` to `tddy_fs_testing`, dropping `tddy-fs` completely from the 5 dev-only crates (`tddy-bsp`, `tddy-limits`, `tddy-screen-sharing`, `tddy-terminal-rpc`, `tddy-tui`) and dropping the unused `tddy-fs` dev-dependency from `tddy-host-roster`.
- **Edge 2 (`tddy-workflow` → `tddy-fs`, P + T):**
  - Kept pure path layout functions in `packages/tddy-workflow/src/artifact_paths.rs` and added pure `session_artifact_candidates` and `session_attachments_from` (zero disk I/O), deleting `artifact_at_sessions_uuid_root`, `resolve_existing_session_artifact[_on]`, `read_session_artifact_utf8[_on]`, `read_session_artifact_utf8_or_placeholder`, and `list_session_attachments[_on]`. Removed `tddy-fs` from `packages/tddy-workflow/{Cargo.toml,BUILD.bazel}`.
  - Added `first_existing_file` and `regular_files_in` helpers in `packages/tddy-fs/src/helpers.rs` with `MemFs` and symlink-following unit tests.
  - Hosted `list_session_attachments[_on]` in `packages/tddy-session-files/src/session_attachments.rs` (with `MemFs` unit tests).
  - Updated all callers (`tddy-workflow-recipes`, `tddy-presenter`, `tddy-agent-launch`, `tddy-daemon-livekit`, `tddy-integration-tests`) to read through their own `Fs` handle or `tddy-session-files` using existing allowlist edges (`P573`, `P489`, `P28`, `P458`, `P523`) — zero new rows added — and removed the deleted reader re-exports from `tddy-core`.
- **Edge 3 (`tddy-rpc` → `tddy-metrics`, P):**
  - Inverted the dependency: defined `listeners`, `RpcCall`, and `RpcCallRecorder` in `packages/tddy-rpc/src/instrumented.rs` (re-exported from `tddy-rpc`), updated `InstrumentedRpcService` to hold `Arc<dyn RpcCallRecorder>`, and removed `tddy-metrics` from `packages/tddy-rpc/{Cargo.toml,BUILD.bazel}`.
  - Re-exported `listeners`, `RpcCall`, `RpcCallRecorder` from `packages/tddy-metrics/src/lib.rs` and implemented `RpcCallRecorder` for `DaemonMetrics` (`deep_module` → `library`), adding an integration test in `packages/tddy-metrics/tests/endpoint.rs`.
  - Updated wiring sites (`tddy-daemon/src/server.rs`, `tddy-daemon-kernel/src/agent_tool_sockets.rs`, `tddy-daemon-livekit/src/common_room_supervisor/rejoin.rs`, `tddy-desktop/src-tauri/src/daemon_host.rs`).
- **Pin test & lockfile:**
  - `//tools/flat-dependencies-cuts/libraries:library_io_cuts_test` (using `bazel/python_test.bzl`) pins all 3 cuts across `Cargo.toml` and live Bazel `genquery`.
  - Synchronized workspace package entries in `Cargo.lock`.
- **Permanent docs updated:** `packages/tddy-fs/docs/filesystem-port.md`, `packages/tddy-workflow/docs/architecture.md`, `packages/tddy-daemon-livekit/docs/livekit-service.md`, `packages/tddy-agent-launch/docs/module-layout.md`.

## Verification

- **Pin test:** `bazelisk test //tools/flat-dependencies-cuts/libraries:library_io_cuts_test` — 3/3 PASSED.
- **Bazel acceptance lists (`scripts/bazel-acceptance.sh` on Linux udoo):**
  - `bootstrap.txt`, `leaf-crates.txt`, `domain-libs.txt`, `rpc-protoc.txt`, `process-libs.txt`, `testing-commons.txt` — 102/102 tests PASSED.
  - `core-crates.txt`, `workflow-recipes.txt`, `process-tests.txt` — 85/85 tests PASSED.
  - Direct Bazel sweep across `tddy-daemon-kernel:all`, `tddy-integration-tests:test-workflow_artifacts_acceptance`, `tddy-bsp:all`, `tddy-terminal-rpc:all`, `tddy-tui:all`, `tddy-agent-launch:tddy-agent-launch-unit`, `tddy-fs:all`, `tddy-fs-testing:all`, `tddy-limits:all`, `tddy-workflow:all`, `tddy-rpc:all`, `tddy-metrics:all`, `tddy-core:all`, `tddy-workflow-recipes:all`, and every non-livekit migrated `test-fs_port` / `test-user_session_spawn_guard` — 208/208 tests PASSED.
  - Note: `tddy-session-files` tests (which dev-depend on `tddy-livekit` / `webrtc-sys`) are blocked on Linux `linux-sandbox` by a pre-existing `webrtc-sys` `scratch` read-only `_bs.out_dir` issue (`tddy-session-files` library itself builds cleanly on Bazel; Cargo CI tests it in full).
- **Formatting:** `rustfmt --edition 2021 --check` passed on all 121 modified/added `.rs` files.
- **File length gate:** `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` was already over 500 production lines (530 → 531 lines from line wrapping; split order tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`). All other modified/added files are under 500 production lines.
- **Backlog:** No `docs/dev/todo/` entries or `packages/*/docs/code-issues/` records were closed by this PR.
