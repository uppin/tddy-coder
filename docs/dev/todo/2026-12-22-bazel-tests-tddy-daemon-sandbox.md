# 2026-12-22 — Bazel: `tddy-daemon-sandbox` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-daemon-sandbox` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 6 of 12 pass as they are. The runner binary is a `test_bins` entry; `sandbox_app_dependency_reverses` passes with `test_data` for `cargo metadata` and a one-line Rust change (it reads `CARGO` at run time). cargo still runs every one of them (`./test -p tddy-daemon-sandbox`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-sandbox/tests/action_sandbox_acceptance.rs` | `sandbox-exec: sandbox_apply: Operation not permitted` (exit 71): it applies a seatbelt profile of its own, which macOS refuses inside Bazel's sandbox; `sandboxed_tddy_coder_writes_under_output_dir` also needs `tddy-coder` |
| `packages/tddy-daemon-sandbox/tests/declared_tools_workspace_jail_acceptance.rs` | needs `rg` (ripgrep) on `PATH` — a host tool the sandbox hides — and runs under a seatbelt profile |
| `packages/tddy-daemon-sandbox/tests/hermetic_build_action_acceptance.rs` | nested seatbelt, exit 71 in the sandbox; all 4 tests pass through `bazel run` of the target, outside the test sandbox |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_spawn_smoke.rs` | starts the runner under a seatbelt profile; fails in the sandbox and through `bazel run`, so the runner's own profile is not the only cause — not yet diagnosed |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_stdio_acceptance.rs` | the runner binds a unix socket under the test's temp directory: `tool ipc bind failed: path must be shorter than SUN_LEN` (104 bytes on macOS), in the sandbox and through `bazel run`; the same path length applies under cargo on macOS, so this is likely a macOS-only failure there too, and passes on Linux |
| `packages/tddy-daemon-sandbox/tests/sandbox_session_stdio_acceptance.rs` | needs the `tddy-tools` binary (`build tddy-tools first`) — `tddy-tools-cli` is not on Bazel, and a test finds its workspace binaries in one directory (the runner is the other) — and a seatbelt profile; its `tddy-agent-launch` source includes now resolve (that crate moved) |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **nested seatbelt (three files, and the profile part of two more)** — a test that applies its own profile must run outside Bazel's test sandbox: a test tag that turns the sandbox off for exactly these targets (the `test_tags` option of `#bazel-rust-2` 5/19 (process-tests)), which leaves hermetic execution and is the operator's call (skill lesson 51).
- **`rg` on `PATH`** — the host's ripgrep inside the test (`test_run_env` with its directory on `PATH`, as for the qemu tests of `#bazel-rust-2` 14/19, an operator call) or a ripgrep a Bazel rule fetches, handed over as `data`.
- **the socket path** — a shorter temp directory for the test (a Rust edit that uses `/tmp` or a short `TMPDIR` for the work directory), because Bazel's own `TEST_TMPDIR` overrides `TMPDIR` and `--test_tmpdir=/tmp/x` was tried and the path was still longer than 104 bytes.
- **`sandbox_runner_spawn_smoke`** — run it with `bazel run //packages/tddy-daemon-sandbox:test-sandbox_runner_spawn_smoke -- --nocapture` and read why `build tddy-sandbox-runner first` or the ready marker fails with the runner present.
- **`sandbox_session_stdio_acceptance`** — `tddy-tools-cli` on Bazel and a directory holding both it and the runner for `TDDY_WORKSPACE_BIN_DIR`; its four `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../tddy-agent-launch/src/…"))` as relative paths and `test_compile_data = ["//packages/tddy-agent-launch:tddy-agent-launch-cargo-files"]` (the crate is on Bazel since `#bazel-rust-2` 18/19).
