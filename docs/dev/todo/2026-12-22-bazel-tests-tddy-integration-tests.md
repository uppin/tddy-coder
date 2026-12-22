# 2026-12-22 — Bazel: `tddy-integration-tests` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-integration-tests` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-integration-tests`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-integration-tests/tests/acceptance_async_backend.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/acceptance_tdd_graph_engine.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/acceptance_tests_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/acp_backend_acceptance.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/acp_host_bridge_acceptance.rs` | runs a workspace binary; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/backend_abstraction.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/backend_args.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/chain_pr_base_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-integration-tests/tests/changeset_failed_on_task_error.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/changeset_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/changeset_transitional_persistence.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/codex_acp_backend.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/codex_backend.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/context_header_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/conversation_output.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/cursor_backend.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/daemon_sessions_layout_regression.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/demo_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/evaluate_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/exploration_artifact_acceptance.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/full_workflow_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/green_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/green_new_agent_session_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/green_submit_remediation_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/opencode_acp_backend.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/plan_hook_session_allocation_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/planning_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/red_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/refactor_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/sandbox_egress_relay_tls.rs` | runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-integration-tests/tests/session_chain_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-integration-tests/tests/session_dir_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/session_lifecycle_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/session_uuid_v7_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/single_session_lifecycle_acceptance.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/stack_child_linking_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-integration-tests/tests/tool_session_provider_route.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/update_docs_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/validate_refactor_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/web_session_creation_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/workflow_artifacts_acceptance.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/workflow_goal_conditions_acceptance.rs` | reads sibling packages |
| `packages/tddy-integration-tests/tests/workflow_graph.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder |
| `packages/tddy-integration-tests/tests/worktree_acceptance.rs` | spawns a child process; runs git |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **needs a sandbox** — the test builds its own sandbox (seatbelt / namespaces): run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19 (process-tests, PR #1308))
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
