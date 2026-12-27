# 2026-12-26 — The LiveKit suites run under Bazel against one shared server

**Type:** Architecture Change

This crate's integration suite is a `livekit` Bazel target: `bazel test --config=livekit`, through
`scripts/bazel-livekit.sh`, against one shared server, in CI's `Rust LiveKit e2e tests` and nowhere
else. Its two lib unit tests already ran hermetically in `tddy-livekit-testkit-unit`; the ignored
throughput probe in `real_git_interop` stays runnable on demand. `livekit` is a capability of
`scripts/bazel-capabilities.sh` (`docker`, `curl`).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-livekit-tests.md).
