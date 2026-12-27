# 2026-12-26 — The LiveKit suites run under Bazel against one shared server

**Type:** Architecture Change

This crate's two LiveKit suites — `real_git_interop` and `remote_git_livekit_acceptance` — are
`livekit` Bazel targets: `bazel test --config=livekit`, through `scripts/bazel-livekit.sh`, against
one shared server, in CI's `Rust LiveKit e2e tests` and nowhere else. They stage the real
`tddy-remote-git-repo` binary they drive (`test_bins`), and their support module resolves it
through `tddy_workspace_bins::built_workspace_bin` instead of walking out of the test executable's
directory.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-livekit-tests.md).
