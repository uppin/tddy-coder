# 2026-12-26 — Every workspace crate builds under Bazel on Linux

`tddy-desktop`, the one crate that built under Bazel on macOS only, builds and tests on Linux against a sysroot of its
own, assembled from pinned Ubuntu 22.04 packages. See [bazel.md](../bazel.md).
