# 2026-12-26 — The builder guest releases with Bazel

**Type:** Architecture Change

The builder guest installs `pkg-config` and the pinned bazelisk, at bake time and again before each run, and runs
`./release` outside the nix shell. The host's `user.bazelrc` is not synced in. `BuiltBinaries::from_dist_dir`
accepts a dist directory without `nix-closure.tar.gz`: binaries Bazel links need no loader closure.

Cross-package record: [changesets/](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-release-build.md).
