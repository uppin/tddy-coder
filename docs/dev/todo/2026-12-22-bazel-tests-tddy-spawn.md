# 2026-12-22 — Bazel: `tddy-spawn` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-spawn` builds under Bazel. Every integration test runs but two, and the in-crate tests have no `-unit` target (`unit_tests = False`). Each file below was run under Bazel and failed for the reason given (skill lesson 34); cargo still runs every one of them (`./test -p tddy-spawn`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-spawn/tests/pre_exec_safety.rs` | `include_str!("../../tddy-daemon-kernel/src/spawn_as_user.rs")` reads a sibling crate's source **at compile time**; the compile sandbox holds only this package's files (`couldn't read packages/tddy-spawn/tests/../../tddy-daemon-kernel/src/spawn_as_user.rs`) |
| `packages/tddy-spawn/tests/spawn_session_id_uuid_v7.rs` | `include_str!("../../tddy-coder/src/run.rs")`: the same compile-time read of a sibling crate (`tddy-coder`) |
| `packages/tddy-spawn/src (unit tests)` | import the `tddy-coder` dev-dependency, which is not on Bazel — no `tddy-spawn-unit` target |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **a sibling crate's source read at compile time** — a macro option `test_compile_data` (labels added to the test targets' `compile_data`, at the same package paths), fed with `//packages/tddy-daemon-kernel:tddy-daemon-kernel-cargo-files` and the `tddy-coder` one. A macro change is its own commit with defaults that keep every caller unchanged. A test that names its own crate's file with `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), …))` needs no option: `include_str!("../src/x.rs")` is the same file under cargo and under Bazel (done here for `grpc_spawn_contract.rs`)
- **`tddy-coder` not on Bazel** — comes back when `tddy-coder` moves (skill lesson 38): add it to `dev_deps` and drop `unit_tests = False`
