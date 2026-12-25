# 2026-12-22 — Bazel: `tddy-sandbox-darwin` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313) — build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

## Why it was deferred

`tddy-sandbox-darwin` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): `sandbox_runner_acceptance` and `secret_channel` pass as they are, with the runner binary as a `test_bins` entry, and `profile_loopback_validity` and `seatbelt_confinement_acceptance` pass as separate non-hermetic targets (`nonhermetic_tests` with `nonhermetic_tag = "seatbelt"`, run with `--config=seatbelt`; the acceptance runner runs them itself on macOS). cargo still runs every one of them (`./test -p tddy-sandbox-darwin`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-sandbox-testkit/tests/sandbox_runner_behavior_acceptance.rs` (moved from `tddy-sandbox-darwin` by the flat-dependency split PR 1) | two of its three tests pass (also under `--config=seatbelt`, outside Bazel's sandbox: the nesting is not the cause); `sandbox_runner_streams_demo_tui_dimensions_on_session_channel` fails after its 10 s wait, with no failure text in the log, also through `bazel run` of the test target (so not the test sandbox), with `tddy-demo-tui` as a `test_bins` entry, with an absolute path to it, and with `TERM` set. **Cause not found.** |

`bazel/acceptance/sandbox-runner.txt` lists the file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **`sandbox_runner_behavior_acceptance`** — find the cause first: run the one test with `bazel test --test_arg=--nocapture --test_env=RUST_LOG=debug`, read the egress log the failing assertion prints (`format_egress_logs`; the message did not reach the log, so start with why a failed assertion prints nothing), and compare with `cargo test -p tddy-sandbox-testkit --test sandbox_runner_behavior_acceptance`. Then drop the `excluded_tests` line (now in `tddy-sandbox-testkit`'s `BUILD.bazel`) and add `tddy-demo-tui` (`//packages/tddy-demo-tui`, already on Bazel) to `test_bins`
