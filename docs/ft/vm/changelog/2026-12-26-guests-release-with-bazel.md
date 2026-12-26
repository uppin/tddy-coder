# 2026-12-26 — VM guests build tddy with Bazel

The tddy host image and the VM testkit's builder run `./release` with Bazel, using a bazelisk pinned by SHA-256.
The first bake downloads Bazel's toolchain and crates, and a download that does not match the pin fails it.

See [tddy-vm.md](../tddy-vm.md).
