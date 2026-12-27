# 2026-12-22 — Bazel: `sandbox_runner_behavior_acceptance` is not confirmed on macOS, and its failures print nothing

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 12/19 (`feature/bazel-rust-2/sandbox-runner`, PR #1313); narrowed by `#bazel-only-rust` 5/16 (PR #1401)

## Why it was deferred

`packages/tddy-sandbox-testkit/tests/sandbox_runner_behavior_acceptance.rs` runs under Bazel, on Linux. Its
`sandbox_runner_streams_demo_tui_dimensions_on_session_channel` needs an absolute path to `tddy-demo-tui`, because
the runner starts that binary with the context dir as its working directory (`tddy_workspace_bins::bin_exe`).

That test also failed on a macOS host, with no failure text, **and it failed there with an absolute path too**. So the
path may not be the macOS cause, and the test has not been run on macOS since. The acceptance lists run it on every
host, so `scripts/bazel-acceptance.sh --all` on macOS may fail on it.

The missing failure text is still in the code: the test runs the runner in-process (`run_exec_plan`), and
`install_sandbox_panic_hook` (`packages/tddy-sandbox-runner/src/runner.rs`) replaces the process's panic hook with one
that writes the panic to the boot log and the failure marker only — it does not call the hook it replaced. A failed
assertion in any of the file's tests therefore prints nothing.

## What would close it

- **macOS** — `bazel test //packages/tddy-sandbox-testkit:test-sandbox_runner_behavior_acceptance --runs_per_test=20` on a macOS host.
- **silent failures** — keep the runner's panic hook out of an in-process test run, or have it call the previous hook.
