# 2026-12-22 — Bazel: `tddy-supervisor` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 2/19 (`feature/bazel-rust-2/codegen`, PR #1307) — build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

## Why it was deferred

`tddy-supervisor` builds under Bazel, but these tests do not run there yet. Each was run once before it was kept here (skill lesson 34); the sibling-reading and socket tests that passed run under Bazel. cargo still runs every one of
them (`./test -p tddy-supervisor`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-supervisor/tests/relayed_io.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/spawn_pty.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_authorization.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_cgroups.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_lifecycle.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_relay.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_sandbox.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_session_lifetime.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `packages/tddy-supervisor/tests/supervisor_streamed_spawn.rs` | runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR` (does not compile) |
| `relay::tests::half_closing_stdin_delivers_eof_and_lets_child_finish_without_reporting_caller_gone` (in-crate, `unit_test_skips`) | fails the same way under cargo on this host (macOS: a half-closed socket reports the caller gone) |

`bazel/acceptance/codegen.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR`** — nine tests compile
  against two environment variables Bazel does not define. `#bazel-rust-2` 4/19 (test-bins) gives a test its binary as `data` and sets
  `CARGO_BIN_EXE_*` from the runfiles; the same node (or `rustc_env`) defines `CARGO_TARGET_TMPDIR` as a path under `TEST_TMPDIR`. Then
  run each: the ones that spawn processes or build a sandbox may need `no-sandbox` (`#bazel-rust-2` 5/19, process-tests).
- **the half-close test** — a platform behaviour of the test on macOS, not of Bazel: fix the test or the relay so a half-closed
  caller socket is not read as gone, in cargo first (`cargo test -p tddy-supervisor --lib half_closing`), then drop the skip.
