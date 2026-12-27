# 2026-12-26 — The LiveKit suites run under Bazel against one shared server

**Type:** Architecture Change

The 37 test files that need a LiveKit server — the 25 suites of this crate, the testkit's
integration suite, the daemon's seven, `tddy-session-lifecycle`'s two and
`tddy-worktree-service`'s two — are `livekit` Bazel targets: `bazel test --config=livekit`, through
`scripts/bazel-livekit.sh`, against one shared server (`LIVEKIT_TESTKIT_WS_URL`), in CI's
`Rust LiveKit e2e tests` and nowhere else. This crate's `livekit_test_placement` guard needs no
server and stays a hermetic target that runs in `Rust tests`. No file is excluded from Bazel any
more; lesson 88 of `.agents/skills/migration-to-bazel/SKILL.md` records the process-per-test trap
the move fixed in the daemon's split-session suite.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-livekit-tests.md).
