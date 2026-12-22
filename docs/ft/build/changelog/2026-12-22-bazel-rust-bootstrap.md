# 2026-12-22 — Bazel builds tddy-fs beside cargo, without nix

The Rust workspace has a second, host-only build: Bazel 9.3.3 with rules_rust (rustc 1.94.1) and the
third-party crates resolved from `Cargo.lock`. `tddy-fs` builds and its five test targets pass with
`scripts/bazel-acceptance.sh`, outside nix. Every worktree shares one repository cache and one 10 GB
disk cache. See [bazel.md](../bazel.md).
