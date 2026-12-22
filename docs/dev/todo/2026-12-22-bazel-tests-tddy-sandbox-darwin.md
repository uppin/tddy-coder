# 2026-12-22 — Bazel: `tddy-sandbox-darwin` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-sandbox-darwin` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-sandbox-darwin`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-sandbox-darwin/tests/profile_loopback_validity.rs` | spawns a child process; needs a sandbox |
| `packages/tddy-sandbox-darwin/tests/sandbox_runner_acceptance.rs` | runs a workspace binary; writes and runs an executable |
| `packages/tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs` | runs a workspace binary |
| `packages/tddy-sandbox-darwin/tests/seatbelt_confinement_acceptance.rs` | spawns a child process; needs a sandbox |
| `packages/tddy-sandbox-darwin/tests/secret_channel.rs` | needs a sandbox |

`bazel/acceptance/sandbox-runner.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **needs a sandbox** — the test builds its own sandbox (seatbelt / namespaces): run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19 (process-tests, PR #1308))
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
