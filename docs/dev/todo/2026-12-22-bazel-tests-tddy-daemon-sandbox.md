# 2026-12-22 — Bazel: `tddy-daemon-sandbox` tests with a failure or no run on record under Bazel

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

Every test file of `tddy-daemon-sandbox` is a Bazel target (`#bazel-only-rust` 2/16), none is left out. The jailed
ones are non-hermetic (`--config=cgroups` on Linux, `--config=seatbelt` on macOS). CI is `ubuntu-24.04`, so the
macOS halves have not been run since they became targets, and one of them has a failure on record.

| Test | What is open |
|---|---|
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_spawn_smoke.rs` | macOS: the generic-pty runner never writes its ready marker, under Bazel's sandbox and outside it (probed under `--config=seatbelt`, 2026-12-24), so `scripts/bazel-acceptance.sh` is expected to report it on a Mac. Not diagnosed |
| `packages/tddy-daemon-sandbox/tests/action_sandbox_acceptance.rs` | macOS: failed inside Bazel's sandbox before it became non-hermetic; not run outside it since |
| `packages/tddy-daemon-sandbox/tests/sandbox_session_stdio_acceptance.rs` | macOS: never run under Bazel. Its `tddy-tools` and runner binaries and its `tddy-agent-launch` source includes are wired |

## What would close it

- On a Mac: `bazel test --config=seatbelt --test_arg=--nocapture //packages/tddy-daemon-sandbox:nonhermetic-test-<stem>`
  for each, and fix what it reports. For `sandbox_runner_spawn_smoke`, start from why the ready marker never appears.
