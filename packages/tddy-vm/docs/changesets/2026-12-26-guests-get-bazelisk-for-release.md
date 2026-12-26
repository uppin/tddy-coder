# 2026-12-26 — Guests that run `./release` get a pinned bazelisk

**Type:** Architecture Change

`guest_toolchain` holds what a Debian guest needs to run `./release`: the bazelisk version and SHA-256 per
architecture, the command that installs it with `pkg-config`, and the guest's `user.bazelrc`. The tddy host recipe
uses it. The Buildroot toolchain `Dockerfile` is compiled into the crate and piped to `docker build -`, so a binary
with no source directory can build the image.

Cross-package record: [changesets/](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-release-build.md).
