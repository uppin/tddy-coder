# 2026-12-25 — Bazel for the Rust crates, streak 3 (6/12): `tddy-e2e` and `tddy-livekit-compat-tests`

**Type:** Feature (build infrastructure)
**PR:** [#1344](https://github.com/uppin/tddy-coder/pull/1344) · **Branch:** `feature/bazel-rust-3/livekit-e2e-compat`

- **Both end-to-end crates on Bazel:** `tddy-e2e` runs all 24 of its suites: the PTY, gRPC and stdio workflows against
  staged `tddy-coder` and `tddy-demo`, and the script contracts against the root scripts and templates. These come in as one
  `//:e2e-root-files` filegroup. `tddy-livekit-compat-tests` runs its library and `livekit_test_placement` guard, and its 25
  LiveKit-container suites stay with cargo.
- **Two flaky suites fixed with signalling:** `grpc_full_workflow` no longer sends a stray feature input into a running
  workflow, and it asserts one exact transition sequence. `stdio_remote_control_acceptance` binds `tddy-coder --grpc 0` and
  connects to the address the child logs. `tddy-coder --stdio --grpc` now logs the bound address.
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md), the LiveKit
  backlog entries, and lesson 75 in `.agents/skills/migration-to-bazel/SKILL.md`.
