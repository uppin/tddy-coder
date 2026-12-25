# Changeset: Flat-dependencies split PR 1 — cut the 12 test-support and test-kit forbidden edges

**Date**: 2026-12-25
**Status**: 🚧 In Progress (Green implemented; validating)
**Type**: Refactor (architecture — flat-dependency prerequisite)
**Complexity**: 3 — 12 forbidden ("no row may hold") test-support / test-kit edges cut across `tddy-testing-commons`, `tddy-test-hosts`, `tddy-acp-stub`, `tddy-session-lifecycle`, `tddy-model-registry`, `tddy-daemon-rpc`, `tddy-sandbox-darwin`, `tddy-vm`, and `tddy-connectrpc`
**Snapshot mode:** full
**Branch**: `feature/flat-deps/cut-test-support-edges` · **Base**: `master`

## Prerequisites

- Lands **before** `#1357` (`feature/bazel-rust-3/flat-dependencies-policy`) and **before** wave-3 (`#1340`–`#1348`) rebases onto `master` (operator landing order: Split PR 1 + Split PR 2 → `#1357` → wave-3 rebase).
- **Lands first, before Split PR 2** (`#1359`, `feature/flat-deps/cut-library-io-edges`); `#1359` rebases onto `master` after this PR merges. The two PRs **do overlap**: `#1359` renames the `tddy_fs::testing` import in every `tests/fs_port.rs` and drops `tddy-fs`'s `testing` feature from every manifest, and this PR deletes `packages/tddy-acp-stub/tests/fs_port.rs`, moves the tests of `tddy-sandbox-darwin`, `tddy-vm` and `tddy-connectrpc`, and edits the manifests and `BUILD.bazel` of `tddy-testing-commons`, `tddy-acp-stub`, `tddy-model-registry`, `tddy-sandbox-darwin`, `tddy-vm` and `tddy-connectrpc`. Only `bazel/python_test.bzl` is identical in both (byte-for-byte `#1357`'s), so that one file merges cleanly; the rest is why they land in sequence.
- **Step 2b (`docs/dev/todo/` & `packages/*/docs/code-issues/`):**
  - `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` — **⚠ DURING**: `sandbox_runner_behavior_acceptance.rs` moves to `tddy-sandbox-testkit/tests/`; update its path if still excluded.
  - `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` — **⚠ DURING**: `vm_library_acceptance.rs` moves to `tddy-vm-testkit/tests/`; update its path and `./vm-tests`.
  - `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` — **⚠ DURING, narrowed (not closed)**: the in-crate unit tests come back onto Bazel here — their "imports `tddy-daemon`" reason is stale (only `tracing` target strings name it), and `bazel test //packages/tddy-model-registry:tddy-model-registry-unit` passed on macOS on 2026-12-25 with `unit_tests = False` removed and nothing else changed. `model_registry_service_acceptance.rs` stays excluded: after the `DaemonConfig` swap it still calls `tddy_session_lifecycle::agent_list_mapping::agent_allowlist_rows` (allowlist row `T22`, `waits_for` `#1343`), and `tddy-session-lifecycle` is not on Bazel until `#1343`. The record is narrowed to that one reason; `#1343` re-enables the file and deletes the record.
  - No claimed code-issues block these moves.

## Flat-dependency classification & edges

Per `#1357`'s flat-dependency policy (`docs/dev/guides/flat-dependencies.md`, planning rules 1, 5, 10 and 11; after the operator's 2026-12-25 reclassifications):

| Package | Class (`crates.json` in `#1357`) | Role in this PR |
|---|---|---|
| `tddy-testing-commons` | `library_for_tests` | Cuts edges to `tddy-core`, `tddy-git-exec`, `tddy-task`, `tddy-sandbox` (4 edges); gains `tddy-workflow` (`contract`, allowed) for `REMOTE_HOOK_LOG`; re-exports `GIT_BIN_ENV` from `tddy-workspace-bins` (`library_for_tests`, already a dependency) |
| `tddy-test-hosts` | `library_for_tests` | Moves `a_tool_host` / `AToolHost` to `tddy_actions::testing`, cutting `tddy-test-hosts` → `tddy-actions` (asks operator before deleting the emptied crate) |
| `tddy-acp-stub` | `library_for_tests` | Drops `tddy-fs` (`std::fs` directly; test program, not production code) |
| `tddy-session-lifecycle` | `deep_module` | Cuts production edge `tddy-session-lifecycle` → `tddy-test-hosts` via operator-approved Q4 closure injection (`ToolHost` factory, no `test-util` feature) |
| `tddy-model-registry` | `deep_module` | Cuts `tddy-model-registry` → `tddy-daemon` (2-line import swap to `tddy_daemon_kernel::config::DaemonConfig`) |
| `tddy-daemon-rpc` | `deep_module` | Cuts `tddy-daemon-rpc` → `tddy-room-testkit` (moves `session_room_exec_tool_acceptance.rs` to `tddy-room-testkit/tests/`) |
| `tddy-sandbox-darwin` | `deep_module` | Cuts `tddy-sandbox-darwin` → `tddy-sandbox-testkit` (moves `sandbox_runner_behavior_acceptance.rs` to `tddy-sandbox-testkit/tests/`) |
| `tddy-vm` | `deep_module` | Cuts `tddy-vm` → `tddy-vm-testkit` (moves 4 VM-testkit tests + `tests/common/` to `tddy-vm-testkit/tests/`, updates `./vm-tests`) |
| `tddy-connectrpc` | `library` | Cuts `tddy-connectrpc` → `tddy-service` (moves `tests/acceptance.rs` to `tddy-service/tests/`) |
| `tddy-changeset` | `deep_module` | Hosts `tddy_changeset::testing` (behind Cargo `testing` feature): the `SessionMetadata` / `Changeset` builders and `write_session_yaml` — the types and `write_session_metadata` are its own |
| `tddy-agent-backend` | `deep_module` | Hosts `tddy_agent_backend::testing` (behind `testing`): the `InvokeRequest` / `InvokeResponse` builders, `assert_backend_error`, the `MockBackend` re-export — the types are its own; re-exports `REMOTE_HOOK_LOG` from `tddy-workflow` |
| `tddy-core` | `deep_module` | `tddy_core::testing` (behind `testing`) only **re-exports** `tddy_changeset::testing` and `tddy_agent_backend::testing`, so callers import one path, as they import those types through `tddy-core` today |
| `tddy-workflow` | `contract` | Receives the protocol constant `REMOTE_HOOK_LOG` (`".tddy/hooks.log"`, the session's file layout) from `tddy-agent-backend` |
| `tddy-git-exec`, `tddy-actions` | `deep_module` | Host their own `::testing` helpers (behind Cargo `testing` feature) |
| `tddy-task` | `deep_module` | Implements `AsRef<[u8]>` for `TerminalCapture`, so `a_capture_showing` stays in `tddy-testing-commons` without naming the type |
| `tddy-service` | `deep_module` | Receives the moved `tddy-connectrpc` acceptance test |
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
- **No new edge without a row from the `::testing` moves** (measured 2026-12-25 against `#1357` at `0abba44043`). Moving helpers into `::testing` modules (the `tddy-fs` `features = ["testing"]` precedent) turns calls from other deep modules' tests into deep → deep edges. With the homes above, **every** crate whose tests call a moved helper already has an allowlist row to the crate it imports from, or is a wiring node:
  - via `tddy_core::testing`: every user of the session-metadata, changeset and invoke builders already has a row to `tddy-core` (they import those types through it today). `tddy-changeset`'s own test uses `tddy_changeset::testing`, its own module — homing the builders in `tddy-core` alone would have given it a row-less edge onto `tddy-core`, and homing them in `tddy-changeset` alone would have given `tddy-session-agents`, `tddy-telegram-control` and `tddy-worktree-service` row-less edges onto it; the re-export avoids both.
  - `tddy_git_exec::testing` (`temp_dir_with_git_repo`), and `tddy_actions::testing` (`a_tool_host`: `tddy-agent-launch` `P417`, `tddy-session-lifecycle` `P526`, `tddy-daemon-rpc` `P460`, `tddy-daemon` wiring): every user already has a row.
  - `remote_target` stays in `tddy-testing-commons` (it uses `crate::stub_scripts`; moving it into a deep module would make that module's production target depend on a library for tests, since the `testing` feature is on under Bazel). Its only use of `tddy-core` was `REMOTE_HOOK_LOG`, which moves down to the `tddy-workflow` contract.
  - Under Bazel the `testing` features are compiled into the production targets (`crate_features`), as `tddy-fs`'s already is; the guard sees the edges, not the features, which is why the pins check edges.
- **Confirmations (rule 1):** This PR cuts 12 forbidden edges that no allowlist row may hold, adds **no** deep → deep edge that lacks a row, and adds **no** allowlist row. New edges it adds, all allowed: `tddy-testing-commons` → `tddy-workflow` (library for tests → contract), `tddy-service` → `tddy-connectrpc` in tests (deep → library), `tddy-room-testkit` / `tddy-sandbox-testkit` / `tddy-vm-testkit` → the crates whose tests they receive (tests-only wiring).
- **Size (rule 10):** Only moves existing test/fixture code between packages (net workspace lines unchanged; `tddy-session-lifecycle` and `tddy-daemon-rpc` shrink slightly; treatment `none`).

## Responsibility

- Cut all 12 test-support and test-kit forbidden edges listed above in both `Cargo.toml` and `BUILD.bazel`.
- Pin all 12 cuts with `//tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (using `bazel/python_test.bzl`, byte-for-byte identical to `#1357`'s).
- Keep Cargo CI and scoped Bazel acceptance tests 100% green.

## Boundaries

- Standalone off `master` (not in `gh stack #1349`; lands before `#1357`).
- Does **not** cut the 3 library I/O edges (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`) — Split PR 2 owns those.
- Does **not** modify `tools/flat-dependencies/*` (`#1357` owns those).
- Deletes `packages/tddy-test-hosts/` and `packages/tddy-acp-stub/tests/fs_port.rs` only with the operator's approval (`AGENTS.md`: ask before deleting files) — given at Step 6e.

## Draft PR contract (Red)

- `bazel/python_test.bzl` (identical byte-for-byte to `#1357`'s)
- `tools/flat-dependencies-cuts/test_support/BUILD.bazel` + `test_support_cuts_test.py` (12 failing tests, one per edge, naming from-crate, to-crate, and exact Cargo/Bazel section)
- This changeset (`docs/dev/1-WIP/2026-12-25-flat-deps-cut-test-support-edges.md`)
- Verified RED on udoo via `bazel test --test_output=errors //tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (12/12 fail for the right reason).
- **STOP at Step 6e** for operator acceptance-test review before `/green`!

## Green steps

1. [x] **Edge 4 (`tddy-testing-commons` → `tddy-sandbox`):** Delete the unused `tddy-sandbox` from `packages/tddy-testing-commons/Cargo.toml` and `BUILD.bazel` (no Rust reference).
2. [x] **Edge 1 (`tddy-testing-commons` → `tddy-core`)** — each helper goes to the crate that owns its types, and `tddy-core` re-exports:
   - Split `builders.rs` by owner. `a_session_metadata`, `a_changeset`, `SessionMetadataBuilder`, `ChangesetBuilder` and `fs::write_session_yaml` (over `write_session_metadata`) move to `tddy_changeset::testing`. `an_invoke_request`, `an_invoke_response` and `InvokeResponseBuilder` move to `tddy_agent_backend::testing`, with `assertions.rs` (`assert_backend_error`, `BackendErrorAssert`) and the `fakes.rs` re-export of `MockBackend`. Each behind a Cargo feature `testing`, `crate_features = ["testing"]` in its `BUILD.bazel`.
   - `tddy_core::testing` (feature `testing`, which turns on `tddy-changeset/testing` and `tddy-agent-backend/testing`) re-exports both modules. Callers switch `tddy_testing_commons::{a_session_metadata, …}` to `tddy_core::testing::{…}`; `packages/tddy-changeset/tests/session_repo_root_resolution_acceptance.rs` uses `tddy_changeset::testing`.
   - `remote_target.rs` **stays** in `tddy-testing-commons` (it uses `crate::stub_scripts`). Move the constant `REMOTE_HOOK_LOG` from `packages/tddy-agent-backend/src/remote_hook_command.rs` to `tddy-workflow` (the session's file layout); `tddy-agent-backend` re-exports it, so `tddy_agent_backend::REMOTE_HOOK_LOG` and `tddy_core::REMOTE_HOOK_LOG` keep resolving and their callers do not change. `remote_target::hook_log_of` uses `tddy_workflow::REMOTE_HOOK_LOG`; add `tddy-workflow` to `tddy-testing-commons`.
   - Remove `tddy-core` from `packages/tddy-testing-commons/{Cargo.toml,BUILD.bazel}`.
3. [x] **Edge 2 (`tddy-testing-commons` → `tddy-git-exec`):**
   - `git_stub.rs` re-exports `GIT_BIN_ENV` from `tddy_workspace_bins::git_stub` (the same constant, already a dependency; `tests/git_stub.rs` `the_variable_is_the_one_tddy_git_exec_reads` keeps checking that the two agree) instead of `tddy_git_exec`. Callers keep importing it from `tddy_testing_commons::git_stub`.
   - `fs::temp_dir_with_git_repo` (the one caller of `tddy_git_exec::git_command`) moves to `tddy_git_exec::testing` (behind `testing`); its callers switch import.
   - Remove `tddy-git-exec` from `packages/tddy-testing-commons/{Cargo.toml,BUILD.bazel}`.
4. [x] **Edge 3 (`tddy-testing-commons` → `tddy-task`):** `wait::a_capture_showing` is the only user of `tddy-task`, through the type `Mutex<TerminalCapture>` alone, and it is built on `eventually` and the private `timed_out()` of the same module. Moving it into `tddy_task::testing` would have to take `eventually` and `timed_out` along (a deep module's `testing` module may not depend on a library for tests, since the feature is on in production under Bazel), and the rest of `wait` (~110 uses) needs them too. So it **stays**, and stops naming the type: `tddy-task` implements `AsRef<[u8]> for TerminalCapture` (returning `buffered_bytes()`, three lines), and `a_capture_showing` becomes generic, `capture: &Mutex<C>` with `C: AsRef<[u8]>`. The ~20 call sites (`a_capture_showing(&handle.capture, …)`) and `timed_out()` do not change. Remove `tddy-task` from `packages/tddy-testing-commons/{Cargo.toml,BUILD.bazel}`.
5. [x] **Edge 5 (`tddy-test-hosts` → `tddy-actions`) & Edge 7 (`tddy-session-lifecycle` → `tddy-test-hosts`):**
   - Move `a_tool_host` / `AToolHost` (218 lines) from `packages/tddy-test-hosts` into `tddy_actions::testing` (behind `testing`) and update callers (`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`). Remove `tddy-actions` from `packages/tddy-test-hosts/{Cargo.toml,BUILD.bazel}` (ask the operator before deleting the emptied `packages/tddy-test-hosts` crate per `AGENTS.md`).
   - Per operator Step 6e Q4 decision: cut `tddy-session-lifecycle` → `tddy-test-hosts` via **closure injection** — `test_util::coding_agents_with_binaries_over` takes a `ToolHost` factory closure (`impl FnOnce(Vec<(String, String)>) -> Arc<dyn tddy_actions::tool::ToolHost>`), with thin test helpers in `tddy-session-lifecycle/tests/support/`, `tddy-daemon-rpc/tests/support/`, and `tddy-daemon/tests/support/` passing `tddy_actions::testing::a_tool_host().with_envs(env).build()` (NO `test-util` Cargo feature on `tddy-session-lifecycle`). Delete `tddy-test-hosts` from `packages/tddy-session-lifecycle/Cargo.toml`.
6. [x] **Edge 6 (`tddy-acp-stub` → `tddy-fs`):** Switch `packages/tddy-acp-stub/src/{agent,main,recorder}.rs` from `tddy_fs::DiskFs` to `std::fs` directly (reason: `tddy-acp-stub` is a test stub binary, not production code), drop its `tests/fs_port.rs` self-test (confirm the deletion with the operator per `AGENTS.md`), remove `tddy-fs` from `packages/tddy-acp-stub/{Cargo.toml,BUILD.bazel}`, and **delete the line `test //packages/tddy-acp-stub:test-fs_port` from `bazel/acceptance/process-libs.txt`** (line 39).
7. [x] **Edge 8 (`tddy-model-registry` → `tddy-daemon`):**
   - Swap the 2 lines `tddy_daemon::config::DaemonConfig` (lines 620 and 634 of `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs`) to `tddy_daemon_kernel::config::DaemonConfig` — the same type: `packages/tddy-daemon/src/config.rs` is `pub use tddy_daemon_kernel::config::*`, and `tddy-daemon-kernel` is already a `[dependencies]` entry (row `P210`). Delete `tddy-daemon` (and its comment) from `packages/tddy-model-registry/Cargo.toml` `[dev-dependencies]`.
   - **Bring the unit tests onto Bazel:** delete `unit_tests = False` and its stale comment from `packages/tddy-model-registry/BUILD.bazel`, and add `test //packages/tddy-model-registry:tddy-model-registry-unit` to `bazel/acceptance/sandbox-runner.txt` (passed on macOS, 2026-12-25).
   - **`model_registry_service_acceptance.rs` stays excluded** until `#1343`: it still calls `tddy_session_lifecycle::agent_list_mapping` (row `T22`). Update the `excluded_tests` comment in `BUILD.bazel` and the `excluded` line in `bazel/acceptance/sandbox-runner.txt` (line 9) to name only `tddy-session-lifecycle`, and narrow `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` to that one reason, saying `#1343` re-enables the file (`test //packages/tddy-model-registry:test-model_registry_service_acceptance`, `tddy-session-lifecycle` in `dev_deps`) and deletes the record.
8. [x] **Edge 9 (`tddy-daemon-rpc` → `tddy-room-testkit`):** Move `packages/tddy-daemon-rpc/tests/session_room_exec_tool_acceptance.rs` to `packages/tddy-room-testkit/tests/`, add `tddy-daemon-rpc` to `packages/tddy-room-testkit/Cargo.toml` `[dev-dependencies]`, and delete `tddy-room-testkit` from `packages/tddy-daemon-rpc/Cargo.toml`. *(Wave-3 coordination: `tddy-room-testkit` moves onto Bazel in `#1340` before `tddy-daemon-rpc` arrives in `#1345`, so `#1340` keeps `tests/session_room_exec_tool_acceptance.rs` excluded on a TODO until `#1345` re-enables it on Bazel.)*
9. [x] **Edge 10 (`tddy-sandbox-darwin` → `tddy-sandbox-testkit`):** Move `packages/tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs` to `packages/tddy-sandbox-testkit/tests/` (`tddy-sandbox-testkit` already depends on `tddy-sandbox-darwin`), remove `tddy-sandbox-testkit` from `packages/tddy-sandbox-darwin/{Cargo.toml,BUILD.bazel}` (the shared `dev_deps` is why every test target of the crate shows the edge), and update `bazel/acceptance/*.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md`.
10. [x] **Edge 11 (`tddy-vm` → `tddy-vm-testkit`):** Move `packages/tddy-vm/tests/{bake_provisioning_acceptance,cloud_init_acceptance,tddy_host_vm_acceptance,vm_library_acceptance}.rs` and `packages/tddy-vm/tests/common/` to `packages/tddy-vm-testkit/tests/` (`tddy-vm-testkit` already depends on `tddy-vm`), remove `tddy-vm-testkit` from `packages/tddy-vm/{Cargo.toml,BUILD.bazel}`, update `./vm-tests`, `bazel/acceptance/vm-libs.txt` (lines 19 and 21 name `//packages/tddy-vm:test-bake_provisioning_acceptance` and `:test-cloud_init_acceptance`), and `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md`.
11. [x] **Edge 12 (`tddy-connectrpc` → `tddy-service`):** Move `packages/tddy-connectrpc/tests/acceptance.rs` to `packages/tddy-service/tests/connectrpc_acceptance.rs`, add `tddy-connectrpc` to `packages/tddy-service/{Cargo.toml,BUILD.bazel}` (`dev_deps`; `deep_module` → `library` is allowed), remove `tddy-service` from `packages/tddy-connectrpc/{Cargo.toml,BUILD.bazel}`, and **in `bazel/acceptance/codegen.txt` replace line 44 `test //packages/tddy-connectrpc:test-acceptance` with `test //packages/tddy-service:test-connectrpc_acceptance`** (the `tddy-service` tests are listed there too).
12. [ ] **Verify:** `bazel test //tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (12/12 pass), the scoped Bazel acceptance lists of every touched crate (`process-libs.txt`, `sandbox-runner.txt`, `codegen.txt`, `vm-libs.txt`, and those of `tddy-changeset`, `tddy-agent-backend`, `tddy-core`, `tddy-workflow`, `tddy-git-exec`, `tddy-task`, `tddy-actions`), and push for full Cargo CI.

## Implementation notes (deviations from the plan, found while greening)

- **`vm_boot_control_acceptance` moves too (Edge 11).** It uses `tests/common/`, which moves with the VM-testkit tests, so it is a fifth test file in `tddy-vm-testkit/tests/`; its line in `bazel/acceptance/vm-libs.txt`, `vm-tests` and `.github/workflows/vm-tests.yml` follow.
- **One `ToolHost` factory instead of per-crate helpers (Edge 7).** `tddy_actions::testing::a_tool_host_with_envs` is the factory `test_util::coding_agents_with_binaries[_over]` is handed (as its first argument), so `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon` need no `tests/support` wrapper; they pass the fn item. Same injection, no `test-util` feature.
- **`AToolHost` answers filesystem questions through `ProcessToolHost`** (the `tddy-fs` port), because `tddy-actions` is guarded by the `#fs-port` test and `src/testing.rs` is production source to that guard.
- **`the_variable_is_the_one_tddy_git_exec_reads` moves** to `tddy-git-exec/tests/git_bin_env_agrees_with_the_stub.rs`: in `tddy-testing-commons` it would compare a constant with itself once the `tddy-git-exec` edge is cut.
- **`temp_dir_with_git_repo`** uses a process-wide counter instead of `uuid` in `tddy_git_exec::testing`, so `tddy-git-exec` gains no dependency.
- **`Cargo.lock` was edited by hand** (no cargo on the Mac); CI's `--locked` build is its check.

## Validation Results

- Ordinary branch (standalone off `master`); one unrelated commit behind `origin/master` (permissions docs, `muse.yaml`) — rebased before the push.
- Snapshot mode: full (off).
- Risk summary: Critical 0 · Warning 1 · Info 1. Diff scan of added Rust lines: no `todo!`, `unimplemented!`, `println!`, `#[allow]`, `FIXME`, or new `unwrap()`.
- ⚠️ Warning: 18 tests of dependent crates fail in the Bazel sandbox on this Mac (PTY / child-process / `gh` tests, e.g. `tddy-spawn:test-child_exit_acceptance`, `tddy-agent-launch:test-agent_env_allow_list`): they produce no child output there and none of them touches a moved helper. Cargo CI is the check.
- ℹ️ Info: `Cargo.lock` edited by hand.
- Bazel: pin test 12/12; acceptance lists `process-libs sandbox-runner codegen vm-libs session-libs testing-commons agent-backend core-crates domain-libs git-seam runtime-libs`: all pass after the `tddy-actions` fs-port fix.
- Changeset sync: every green step implemented (see *Implementation notes* for the deviations); nothing silently dropped.

## TODO

- [x] Create changeset (this document)
- [x] Create failing pin test (`tools/flat-dependencies-cuts/test_support/test_support_cuts_test.py`) + `bazel/python_test.bzl`
- [x] Run pin test on udoo and verify all 12 assertions fail for the right reason
- [x] Plan revised 2026-12-25 after review: helpers homed with the owners of their types (`tddy_changeset::testing`, `tddy_agent_backend::testing`, re-exported by `tddy_core::testing`); `remote_target` stays, `REMOTE_HOOK_LOG` moves down to `tddy-workflow`; `GIT_BIN_ENV` re-exported from `tddy-workspace-bins`; `a_capture_showing` stays and becomes generic over `AsRef<[u8]>` (so `eventually` and `timed_out()` need not move); acceptance lists `process-libs.txt`, `sandbox-runner.txt`, `codegen.txt`, `vm-libs.txt` updated in the steps; model-registry unit tests back on Bazel, the todo narrowed to `#1343`; overlap with `#1359` stated, this PR lands first
- [x] USER REVIEW — acceptance tests (Step 6e — approved, including the deletion of emptied `packages/tddy-test-hosts/` and `packages/tddy-acp-stub/tests/fs_port.rs`)
- [x] TDD Green — Green steps 1–11 implemented; step 12 (verify): pin test and Bazel acceptance lists pass locally, Cargo CI pending
- [ ] Validate & wrap (`/validate-changes` → `/pr-wrap`)
