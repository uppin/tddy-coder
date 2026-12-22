# 2026-12-22 — Bazel: `tddy-daemon-extensions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 9/11 (PR #1300, `feature/bazel-rust/rpc-transports`)

## Why it was deferred

`tddy-daemon-extensions` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-daemon-extensions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-extensions/tests/livekit_is_a_satellite.rs` | reads the whole workspace with `cargo metadata` |
| `packages/tddy-daemon-extensions/tests/telegram_is_a_satellite.rs` | reads the whole workspace with `cargo metadata` |

`bazel/acceptance/rpc-transports.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

`tddy-testing-commons` is on Bazel (`#bazel-rust 12/12`) and the toolchain's cargo reaches the tests as
`CARGO` (`test_data` + `test_run_env`, as `tddy-testing-commons`' own `dependency_graph` tests use it). What is
left is the input: `WorkspaceGraph::load()` runs `cargo metadata --no-deps` over **this checkout's** workspace,
which needs every member's `Cargo.toml` and the files that define its targets (`src/`, `tests/`, `build.rs`,
`benches/`, `examples/`) in the runfiles. A glob cannot cross a package boundary, so:

- have `tddy_rust_crate` declare a `<name>-cargo-files` filegroup per crate (its `Cargo.toml`, `src/**`,
  `tests/**`, `build.rs`, `benches/**`, `examples/**`), and give each crate that is not on Bazel yet a
  `BUILD.bazel` holding just that filegroup (as `tddy-coding-agent-specs` did for `specs`);
- list them all, plus the root `Cargo.toml` and `Cargo.lock`, as `test_data` of this crate, and add the two
  tests to `bazel/acceptance/*.txt`.

This closes by itself as the remaining crates come onto Bazel: each one that does adds its filegroup.
