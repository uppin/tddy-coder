# 2026-12-22 — Bazel: `tddy-model-registry` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-model-registry` builds under Bazel and every test but the one below runs there, the in-crate unit tests included (`tddy-model-registry-unit`, back on Bazel with the flat-dependency split PR 1: they never needed `tddy-daemon`, only `tracing` target strings name it). cargo still runs every one of them (`./test -p tddy-model-registry`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs` | `error[E0433]`: `tddy_session_lifecycle` is not linked — it is not on Bazel (`tddy_session_lifecycle::agent_list_mapping::agent_allowlist_rows`) |

`bazel/acceptance/sandbox-runner.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate `tddy-session-lifecycle`** — comes back by itself when it is on Bazel (`#1343`, behind `2026-12-22-bazel-rust-3-native-sdks.md`): that node adds `tddy-session-lifecycle` to this crate's `dev_deps`, deletes the `excluded_tests` line, moves the file to a `test //packages/tddy-model-registry:test-model_registry_service_acceptance` line of its list (skill lesson 38) and deletes this record
