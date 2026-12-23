# 2026-12-22 — Bazel: `tddy-sandbox-darwin` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-sandbox-darwin` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): `sandbox_runner_acceptance` and `secret_channel` pass as they are, with the runner binary as a `test_bins` entry. cargo still runs every one of them (`./test -p tddy-sandbox-darwin`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-sandbox-darwin/tests/profile_loopback_validity.rs` | `sandbox-exec: sandbox_apply: Operation not permitted` — the test applies a seatbelt profile, and macOS refuses a second one inside Bazel's own darwin-sandbox |
| `packages/tddy-sandbox-darwin/tests/seatbelt_confinement_acceptance.rs` | the same: `expected exit 0, got 71`, `sandbox_apply: Operation not permitted` |
| `packages/tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs` | two of its three tests pass; `sandbox_runner_streams_demo_tui_dimensions_on_session_channel` fails after its 10 s wait, with no failure text in the log, also through `bazel run` of the test target (so not the test sandbox), with `tddy-demo-tui` as a `test_bins` entry, with an absolute path to it, and with `TERM` set. **Cause not found.** |

`bazel/acceptance/sandbox-runner.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **needs a seatbelt profile of its own (two files)** — these tests must apply their own profile, which cannot nest. They need a run outside Bazel's test sandbox: a test tag that turns the sandbox off for exactly these targets (the `test_tags` option `#bazel-rust-2` 5/19 plans), which leaves hermetic execution for them and is the operator's decision to take, or a Linux runner where the nesting rule does not exist (the other jails)
- **`sandbox_runner_behavior_acceptance`** — find the cause first: run the one test with `bazel test --test_arg=--nocapture --test_env=RUST_LOG=debug`, read the egress log the failing assertion prints (`format_egress_logs`; the message did not reach the log, so start with why a failed assertion prints nothing), and compare with `cargo test -p tddy-sandbox-darwin --test sandbox_runner_behavior_acceptance`. Then drop the `excluded_tests` line and add `tddy-demo-tui` (`//packages/tddy-demo-tui`, already on Bazel) to `test_bins`
