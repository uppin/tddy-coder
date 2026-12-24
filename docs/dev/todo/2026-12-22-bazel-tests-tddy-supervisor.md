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

- **runs the `tddy-supervisor` binary through `CARGO_BIN_EXE_tddy-supervisor` and writes into `CARGO_TARGET_TMPDIR`** — `test_bins = {"tddy-supervisor": ":bin-tddy-supervisor"}`, the runtime trusted temp root (`the_trusted_tmp_root()`), and `nonhermetic_tag = "host-root"` (`--config=host-root`) are now wired in `packages/tddy-supervisor/BUILD.bazel` and `tests/support/mod.rs` (the three Linux-only suites `supervisor_service_environment`, `supervisor_socket_handoff`, and `supervisor_user_sockets` pass 20/20 under `--config=host-root`). What remains is screening these nine excluded files under `--config=host-root` and moving the passing ones into `nonhermetic_tests`.
- **the half-close test** — a platform behaviour of the relay on macOS, not of Bazel; see
  [the relay entry](2026-12-24-supervisor-relay-half-close-reports-gone-on-macos.md) for the `poll` difference and the remedy, then drop the skip.
