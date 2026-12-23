# 2026-12-22 — Bazel: `tddy-integration-tests` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-integration-tests` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 6 of 45 pass as they are. Three of the 45 run: the ones that do not reach `tests/common/mod.rs`. `workflow_goal_conditions_acceptance` runs with `test_compile_data`, the sibling sources it reads with a relative `include_str!`. cargo still runs every one of them (`./test -p tddy-integration-tests`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-integration-tests/tests/acceptance_async_backend.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/acceptance_tdd_graph_engine.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/acceptance_tests_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/acp_backend_acceptance.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/acp_host_bridge_acceptance.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/backend_abstraction.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/backend_args.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/changeset_failed_on_task_error.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/changeset_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/changeset_transitional_persistence.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/codex_acp_backend.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/codex_backend.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/context_header_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/conversation_output.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/cursor_backend.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/daemon_sessions_layout_regression.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/demo_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/evaluate_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/exploration_artifact_acceptance.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/full_workflow_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/green_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/green_new_agent_session_contract.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/green_submit_remediation_contract.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/opencode_acp_backend.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/plan_hook_session_allocation_contract.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/planning_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/red_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/refactor_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/session_dir_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/session_lifecycle_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/session_uuid_v7_contract.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/single_session_lifecycle_acceptance.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs` | needs the `tddy-coder` binary (`workspace_bin("tddy-coder")`) and the crate |
| `packages/tddy-integration-tests/tests/tool_session_provider_route.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/update_docs_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/validate_refactor_integration.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/web_session_creation_contract.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/workflow_artifacts_acceptance.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/workflow_graph.rs` | `mod common;` — `tests/common/mod.rs` calls `tddy_coder::headless_from_spec`, and `tddy-coder` is not on Bazel (`unresolved module or unlinked crate `tddy_coder``) |
| `packages/tddy-integration-tests/tests/chain_pr_base_acceptance.rs` | calls the host's `git` directly through a helper (`init`, `fetch origin`, `worktree add`), not the stub: it passed once and failed 3 of 5 runs under load (`cannot copy … templates/hooks`, `Invalid argument`, `Unable to read current working directory`) |
| `packages/tddy-integration-tests/tests/session_chain_acceptance.rs` | calls the host's `git` directly through a helper (`init`, `fetch origin`, `worktree add`), not the stub: it passed once and failed 3 of 5 runs under load (`cannot copy … templates/hooks`, `Invalid argument`, `Unable to read current working directory`) |
| `packages/tddy-integration-tests/tests/worktree_acceptance.rs` | calls the host's `git` directly through a helper (`init`, `fetch origin`, `worktree add`), not the stub: it passed once and failed 3 of 5 runs under load (`cannot copy … templates/hooks`, `Invalid argument`, `Unable to read current working directory`) |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **host `git` (three files)** — route the helper through the stub git (`tddy-git-exec`, `TDDY_GIT_BIN`) as the other tests do, then the remotes/diff/merge stubs of `#bazel-rust-2` 11/19, 13/19 and 16/19 as each needs them; drop the `excluded` line once it passes `--runs_per_test=20` on the stub.
- **uses excluded crate `tddy-coder`** — all 39 files come back by themselves when `tddy-coder` is on Bazel: the node that moves it adds it to `dev_deps` and deletes the `excluded_tests` (skill lesson 38). `tddy_coder_acp_agent_acceptance` also needs `tddy-coder` as a `test_bins` entry. The crate is `lib = False` with no binary: a tests-only package.
