# 2026-12-22 — Bazel: `tddy-model-registry` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-model-registry` builds under Bazel and every test but the one below runs there. I ran each planned exclusion (skill lesson 34): `model_registry_store_unit` passes as it is. cargo still runs every one of them (`./test -p tddy-model-registry`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs` | `error[E0433]`: `tddy_daemon` and `tddy_session_lifecycle` are not linked — neither is on Bazel |
| `packages/tddy-model-registry/src (unit tests)` | import `tddy-daemon` as a dev-dependency, which is not on Bazel — no `tddy-model-registry-unit` target |

`bazel/acceptance/sandbox-runner.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate X** — comes back by itself when X is on Bazel (`tddy-daemon` and `tddy-session-lifecycle`, both behind `2026-12-22-bazel-protobuf-codegen-build-scripts.md` and `2026-12-22-bazel-vm-crates.md`): the node that moves the last of them adds it to this crate's `dev_deps`, deletes the `excluded_tests` line and `unit_tests = False`, and moves the file to a `test` line of its list (skill lesson 38)
