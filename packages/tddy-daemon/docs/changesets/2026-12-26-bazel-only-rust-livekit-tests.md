# 2026-12-26 — The LiveKit suites run under Bazel against one shared server

**Type:** Architecture Change

This crate's seven LiveKit suites are `livekit` Bazel targets: `bazel test --config=livekit`,
through `scripts/bazel-livekit.sh`, against one shared server (`LIVEKIT_TESTKIT_WS_URL`), in CI's
`Rust LiveKit e2e tests` and nowhere else — no suite starts a container of its own any more. The
suites spawn the real `bin-tddy-daemon`, whose toolchain lookup is pointed at the staged
`tddy-daemon-test-bin-dir` (`test_run_env`), and `session_room_cross_host_acceptance` names its
common room per fixture, not per process: Bazel runs a binary's `#[serial]` tests in one process,
so daemon generations reused one lobby and fought over the same two fixed instance ids
(lesson 88 of `.agents/skills/migration-to-bazel/SKILL.md`).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-livekit-tests.md).
