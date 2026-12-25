# Changeset: Flat-dependencies split PR 1 — cut the 12 test-support and test-kit forbidden edges

**Date**: 2026-12-25
**Status**: 🚧 In Progress (Draft PR — Step 6e STOP for operator acceptance-test review)
**Type**: Refactor (architecture — flat-dependency prerequisite)
**Complexity**: 3 — 12 forbidden ("no row may hold") test-support / test-kit edges cut across `tddy-testing-commons`, `tddy-test-hosts`, `tddy-acp-stub`, `tddy-session-lifecycle`, `tddy-model-registry`, `tddy-daemon-rpc`, `tddy-sandbox-darwin`, `tddy-vm`, and `tddy-connectrpc`
**Snapshot mode:** full
**Branch**: `feature/flat-deps/cut-test-support-edges` · **Base**: `master`

## Prerequisites

- Lands **before** `#1357` (`feature/bazel-rust-3/flat-dependencies-policy`) and **before** wave-3 (`#1340`–`#1348`) rebases onto `master` (operator landing order: Split PR 1 + Split PR 2 → `#1357` → wave-3 rebase).
- Runs in parallel with Split PR 2 (`feature/flat-deps/cut-library-io-edges`): zero overlapping files except `bazel/python_test.bzl`, which is byte-for-byte identical to `#1357`'s version so rebases merge cleanly.
- **Step 2b (`docs/dev/todo/` & `packages/*/docs/code-issues/`):**
  - `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` — **⚠ DURING**: `sandbox_runner_behavior_acceptance.rs` moves to `tddy-sandbox-testkit/tests/`; update its path if still excluded.
  - `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` — **⚠ DURING**: `vm_library_acceptance.rs` moves to `tddy-vm-testkit/tests/`; update its path and `./vm-tests`.
  - No claimed code-issues block these moves.

## Flat-dependency classification & edges

Per `#1357`'s flat-dependency policy (`docs/dev/guides/flat-dependencies.md`, planning rules 1, 5, 10 and 11; after the operator's 2026-12-25 reclassifications):

| Package | Class (`crates.json` in `#1357`) | Role in this PR |
|---|---|---|
| `tddy-testing-commons` | `library_for_tests` | Cuts edges to `tddy-core`, `tddy-git-exec`, `tddy-task`, `tddy-sandbox` (4 edges) |
| `tddy-test-hosts` | `library_for_tests` | Moves `a_tool_host` / `AToolHost` to `tddy_actions::testing`, cutting `tddy-test-hosts` → `tddy-actions` (asks operator before deleting the emptied crate) |
| `tddy-acp-stub` | `library_for_tests` | Drops `tddy-fs` (`std::fs` directly; test program, not production code) |
| `tddy-session-lifecycle` | `deep_module` | Cuts production edge `tddy-session-lifecycle` → `tddy-test-hosts` via operator-approved Q4 closure injection (`ToolHost` factory, no `test-util` feature) |
| `tddy-model-registry` | `deep_module` | Cuts `tddy-model-registry` → `tddy-daemon` (2-line import swap to `tddy_daemon_kernel::config::DaemonConfig`) |
| `tddy-daemon-rpc` | `deep_module` | Cuts `tddy-daemon-rpc` → `tddy-room-testkit` (moves `session_room_exec_tool_acceptance.rs` to `tddy-room-testkit/tests/`) |
| `tddy-sandbox-darwin` | `deep_module` | Cuts `tddy-sandbox-darwin` → `tddy-sandbox-testkit` (moves `sandbox_runner_behavior_acceptance.rs` to `tddy-sandbox-testkit/tests/`) |
| `tddy-vm` | `deep_module` | Cuts `tddy-vm` → `tddy-vm-testkit` (moves 4 VM-testkit tests + `tests/common/` to `tddy-vm-testkit/tests/`, updates `./vm-tests`) |
| `tddy-connectrpc` | `library` | Cuts `tddy-connectrpc` → `tddy-service` (moves `tests/acceptance.rs` to `tddy-service/tests/`) |
| `tddy-core`, `tddy-git-exec`, `tddy-task`, `tddy-actions`, `tddy-service` | `deep_module` | Host their own `::testing` helpers (behind Cargo `testing` feature) or receive moved tests |
| `tddy-room-testkit`, `tddy-sandbox-testkit`, `tddy-vm-testkit` | `wiring_tests_only` | Receive moved wiring-level integration tests |

- **Edges cut (12 of 15 remaining forbidden "no row may hold" edges):**
  1. `tddy-testing-commons` → `tddy-core` (P)
  2. `tddy-testing-commons` → `tddy-git-exec` (P)
  3. `tddy-testing-commons` → `tddy-task` (P)
  4. `tddy-testing-commons` → `tddy-sandbox` (P — unused dependency)
  5. `tddy-test-hosts` → `tddy-actions` (P)
  6. `tddy-acp-stub` → `tddy-fs` (P + T)
  7. `tddy-session-lifecycle` → `tddy-test-hosts` (P)
  8. `tddy-model-registry` → `tddy-daemon` (T)
  9. `tddy-daemon-rpc` → `tddy-room-testkit` (T)
  10. `tddy-sandbox-darwin` → `tddy-sandbox-testkit` (T)
  11. `tddy-vm` → `tddy-vm-testkit` (T)
  12. `tddy-connectrpc` → `tddy-service` (T)
- **Note on baseline `T` rows from `::testing` moves:** Moving helpers from `tddy-testing-commons` / `tddy-test-hosts` into `tddy_core::testing`, `tddy_git_exec::testing`, `tddy_task::testing`, and `tddy_actions::testing` (following the `tddy-fs` `features = ["testing"]` precedent) turns calls from other deep modules' tests into deep → deep `T` edges. Many of those crates already carry a `P` row to those modules; any remaining new `T` edge is measured as baseline when `#1357` rebases onto this PR (before `#1357` lands), so it is baseline, not a post-policy addition.
- **Confirmations (rule 1):** This PR cuts 12 forbidden edges that no allowlist row may hold, adds **no** production deep → deep edge, and adds **no** allowlist row (this PR lands before `#1357`).
- **Size (rule 10):** Only moves existing test/fixture code between packages (net workspace lines unchanged; `tddy-session-lifecycle` and `tddy-daemon-rpc` shrink slightly; treatment `none`).

## Responsibility

- Cut all 12 test-support and test-kit forbidden edges listed above in both `Cargo.toml` and `BUILD.bazel`.
- Pin all 12 cuts with `//tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (using `bazel/python_test.bzl`, byte-for-byte identical to `#1357`'s).
- Keep Cargo CI and scoped Bazel acceptance tests 100% green.

## Boundaries

- Standalone off `master` (not in `gh stack #1349`; lands before `#1357`).
- Does **not** cut the 3 library I/O edges (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`) — Split PR 2 owns those.
- Does **not** modify `tools/flat-dependencies/*` (`#1357` owns those).
- Does **not** delete `packages/tddy-test-hosts/` or `packages/tddy-acp-stub/tests/fs_port.rs` without explicit operator approval (`AGENTS.md`: ask before deleting files).

## Draft PR contract (Red)

- `bazel/python_test.bzl` (identical byte-for-byte to `#1357`'s)
- `tools/flat-dependencies-cuts/test_support/BUILD.bazel` + `test_support_cuts_test.py` (12 failing tests, one per edge, naming from-crate, to-crate, and exact Cargo/Bazel section)
- This changeset (`docs/dev/1-WIP/2026-12-25-flat-deps-cut-test-support-edges.md`)
- Verified RED on udoo via `bazel test --test_output=errors //tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (12/12 fail for the right reason).
- **STOP at Step 6e** for operator acceptance-test review before `/green`!

## Green steps

1. [ ] **Edge 4 (`tddy-testing-commons` → `tddy-sandbox`):** Delete unused `tddy-sandbox` from `packages/tddy-testing-commons/Cargo.toml` and `BUILD.bazel` (0 Rust refs).
2. [ ] **Edge 1 (`tddy-testing-commons` → `tddy-core`):** Move `builders.rs`, `assertions.rs`, the `fakes.rs` re-export of `MockBackend`, `fs::write_session_yaml`, and `remote_target.rs` (needs only `tddy_core::REMOTE_HOOK_LOG`) to `tddy_core::testing` behind Cargo feature `testing` (`crate_features = ["testing"]` in `packages/tddy-core/BUILD.bazel`). Mechanically update callers' imports (`a_session_metadata`, `remote_target`, `builders`) and remove `tddy-core` from `packages/tddy-testing-commons/{Cargo.toml,BUILD.bazel}`.
3. [ ] **Edge 2 (`tddy-testing-commons` → `tddy-git-exec`):** Move `fs::temp_dir_with_git_repo` and git-stub helpers to `tddy_git_exec::testing` (behind `testing` feature); update callers to import `GIT_BIN_ENV` from `tddy_git_exec`; remove `tddy-git-exec` from `packages/tddy-testing-commons/{Cargo.toml,BUILD.bazel}`.
4. [ ] **Edge 3 (`tddy-testing-commons` → `tddy-task`):** Move the `wait.rs` helpers taking `TerminalCapture` to `tddy_task::testing` (behind `testing` feature), keeping the other `wait` helpers (~110 uses) in `tddy-testing-commons`; remove `tddy-task` from `packages/tddy-testing-commons/{Cargo.toml,BUILD.bazel}`.
5. [ ] **Edge 5 (`tddy-test-hosts` → `tddy-actions`) & Edge 7 (`tddy-session-lifecycle` → `tddy-test-hosts`):**
   - Move `a_tool_host` / `AToolHost` (218 lines) from `packages/tddy-test-hosts` into `tddy_actions::testing` (behind `testing` feature) and update callers (`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`). Remove `tddy-actions` from `packages/tddy-test-hosts/{Cargo.toml,BUILD.bazel}` (ask operator before deleting the emptied `packages/tddy-test-hosts` crate per `AGENTS.md`).
   - Per operator Step 6e Q4 decision: cut `tddy-session-lifecycle` → `tddy-test-hosts` via **closure injection** — `test_util::coding_agents_with_binaries_over` takes a `ToolHost` factory closure (`impl FnOnce(Vec<(String, String)>) -> Arc<dyn tddy_actions::tool::ToolHost>`), with thin test helpers in `tddy-session-lifecycle/tests/support/`, `tddy-daemon-rpc/tests/support/`, and `tddy-daemon/tests/support/` passing `tddy_actions::testing::a_tool_host().with_envs(env).build()` (NO `test-util` Cargo feature on `tddy-session-lifecycle`). Delete `tddy-test-hosts` from `packages/tddy-session-lifecycle/Cargo.toml`.
6. [ ] **Edge 6 (`tddy-acp-stub` → `tddy-fs`):** Switch `packages/tddy-acp-stub/src/{agent,main,recorder}.rs` from `tddy_fs::DiskFs` to `std::fs` directly (reason: `tddy-acp-stub` is a test stub binary, not production code), drop its `tests/fs_port.rs` self-test (confirm file deletion with operator per `AGENTS.md`), and remove `tddy-fs` from `packages/tddy-acp-stub/{Cargo.toml,BUILD.bazel}`.
7. [ ] **Edge 8 (`tddy-model-registry` → `tddy-daemon`):** Swap the 2 lines `tddy_daemon::config::DaemonConfig` (lines 620 & 634 of `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs`) to `tddy_daemon_kernel::config::DaemonConfig` (`tddy-daemon-kernel` is already a direct dep) and delete `tddy-daemon` from `packages/tddy-model-registry/Cargo.toml` `[dev-dependencies]`.
8. [ ] **Edge 9 (`tddy-daemon-rpc` → `tddy-room-testkit`):** Move `packages/tddy-daemon-rpc/tests/session_room_exec_tool_acceptance.rs` to `packages/tddy-room-testkit/tests/`, add `tddy-daemon-rpc` to `packages/tddy-room-testkit/Cargo.toml` `[dev-dependencies]`, and delete `tddy-room-testkit` from `packages/tddy-daemon-rpc/Cargo.toml`. *(Wave-3 coordination: `tddy-room-testkit` moves onto Bazel in `#1340` before `tddy-daemon-rpc` arrives in `#1345`, so `#1340` keeps `tests/session_room_exec_tool_acceptance.rs` excluded on a TODO until `#1345` re-enables it on Bazel.)*
9. [ ] **Edge 10 (`tddy-sandbox-darwin` → `tddy-sandbox-testkit`):** Move `packages/tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs` to `packages/tddy-sandbox-testkit/tests/` (`tddy-sandbox-testkit` already depends on `tddy-sandbox-darwin`), remove `tddy-sandbox-testkit` from `packages/tddy-sandbox-darwin/{Cargo.toml,BUILD.bazel}`, and update `bazel/acceptance/*.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md`.
10. [ ] **Edge 11 (`tddy-vm` → `tddy-vm-testkit`):** Move `packages/tddy-vm/tests/{bake_provisioning_acceptance,cloud_init_acceptance,tddy_host_vm_acceptance,vm_library_acceptance}.rs` and `packages/tddy-vm/tests/common/` to `packages/tddy-vm-testkit/tests/` (`tddy-vm-testkit` already depends on `tddy-vm`), remove `tddy-vm-testkit` from `packages/tddy-vm/{Cargo.toml,BUILD.bazel}`, update `./vm-tests`, `bazel/acceptance/*.txt`, and `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md`.
11. [ ] **Edge 12 (`tddy-connectrpc` → `tddy-service`):** Move `packages/tddy-connectrpc/tests/acceptance.rs` to `packages/tddy-service/tests/connectrpc_acceptance.rs`, add `tddy-connectrpc` to `packages/tddy-service/{Cargo.toml,BUILD.bazel}` (`dev_deps`; `deep_module` → `library` is allowed), and remove `tddy-service` from `packages/tddy-connectrpc/{Cargo.toml,BUILD.bazel}`.
12. [ ] **Verify:** Run `bazel test //tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (12/12 pass), scoped Bazel acceptance lists for every touched crate, and push for full Cargo CI.

## TODO

- [x] Create changeset (this document)
- [x] Create failing pin test (`tools/flat-dependencies-cuts/test_support/test_support_cuts_test.py`) + `bazel/python_test.bzl`
- [x] Run pin test on udoo and verify all 12 assertions fail for the right reason
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE; includes confirming deletion of emptied `packages/tddy-test-hosts/` and `packages/tddy-acp-stub/tests/fs_port.rs`)
- [ ] TDD Green — Green steps 1–12
- [ ] Validate & wrap (`/validate-changes` → `/pr-wrap`)
