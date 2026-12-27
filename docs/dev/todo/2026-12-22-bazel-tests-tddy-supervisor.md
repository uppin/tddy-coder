# 2026-12-22 — Bazel: one skipped `tddy-supervisor` relay test waits for the macOS half-close fix

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 2/19 (`feature/bazel-rust-2/codegen`, PR #1307) — build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

## Where it stands

`tddy-supervisor` builds under Bazel and every test file of it runs there: the real-binary suites and the ownership
unit tests under `--config=host-root` (`#bazel-only-rust` 2/16). One in-crate test is still skipped.

| Test | Why it is skipped |
|---|---|
| `relay::tests::half_closing_stdin_delivers_eof_and_lets_child_finish_without_reporting_caller_gone` (in-crate, `unit_test_skips`) | fails the same way under cargo on this host (macOS: a half-closed socket reports the caller gone) |

## What would close it

- **the half-close test** — a platform behaviour of the relay on macOS, not of Bazel; see
  [the relay entry](2026-12-24-supervisor-relay-half-close-reports-gone-on-macos.md) for the `poll` difference and
  the remedy, then drop the skip.
