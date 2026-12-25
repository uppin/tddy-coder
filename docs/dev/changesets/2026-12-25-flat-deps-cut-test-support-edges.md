# 2026-12-25 — Flat-dependencies split PR 1: the 12 test-support and test-kit forbidden edges cut

Standalone off `master`; lands before `#1357` (the flat-dependency policy) and before split PR 2 (`#1359`).
Pinned by `//tools/flat-dependencies-cuts/test_support:test_support_cuts_test` (12 tests, one per edge).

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

## Where the helpers live now

- `tddy_changeset::testing` (feature `testing`): the `SessionMetadata` / `Changeset` builders and `write_session_yaml`.
- `tddy_agent_backend::testing`: the `InvokeRequest` / `InvokeResponse` builders, `assert_backend_error`, `MockBackend`.
- `tddy_core::testing`: re-exports both, so callers import one path.
- `tddy_git_exec::testing::temp_dir_with_git_repo`; `tddy_actions::testing::{a_tool_host, a_tool_host_with_envs}`.
- `REMOTE_HOOK_LOG` is defined by `tddy-workflow` (re-exported by `tddy-agent-backend` and `tddy-core`).
- `tddy_testing_commons::wait::a_capture_showing` is generic over `AsRef<[u8]>` (`tddy-task` implements it for `TerminalCapture`).
- Moved tests: `session_room_exec_tool_acceptance` → `tddy-room-testkit`; `sandbox_runner_behavior_acceptance` → `tddy-sandbox-testkit`; five VM real-boot suites + `tests/common` → `tddy-vm-testkit`; connectrpc `acceptance` → `tddy-service/tests/connectrpc_acceptance.rs`.
- Deleted: the emptied `tddy-test-hosts` crate and `tddy-acp-stub/tests/fs_port.rs` (operator-approved).

## Implementation notes (deviations from the plan, found while greening)

- **`vm_boot_control_acceptance` moves too (Edge 11).** It uses `tests/common/`, which moves with the VM-testkit tests, so it is a fifth test file in `tddy-vm-testkit/tests/`; its line in `bazel/acceptance/vm-libs.txt`, `vm-tests` and `.github/workflows/vm-tests.yml` follow.
- **One `ToolHost` factory instead of per-crate helpers (Edge 7).** `tddy_actions::testing::a_tool_host_with_envs` is the factory `test_util::coding_agents_with_binaries[_over]` is handed (as its first argument), so `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon` need no `tests/support` wrapper; they pass the fn item. Same injection, no `test-util` feature.
- **`AToolHost` answers filesystem questions through `ProcessToolHost`** (the `tddy-fs` port), because `tddy-actions` is guarded by the `#fs-port` test and `src/testing.rs` is production source to that guard.
- **`the_variable_is_the_one_tddy_git_exec_reads` moves** to `tddy-git-exec/tests/git_bin_env_agrees_with_the_stub.rs`: in `tddy-testing-commons` it would compare a constant with itself once the `tddy-git-exec` edge is cut.
- **`temp_dir_with_git_repo`** uses a process-wide counter instead of `uuid` in `tddy_git_exec::testing`, so `tddy-git-exec` gains no dependency.
- **`Cargo.lock` was edited by hand** (no cargo on the Mac); CI's `--locked` build is its check.

