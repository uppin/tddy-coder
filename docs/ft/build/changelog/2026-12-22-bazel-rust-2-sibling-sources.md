# 2026-12-22 — Bazel runs the architecture tests that read sibling crates

Every Rust crate on Bazel declares a `<name>-cargo-files` target (its manifest and the files cargo reads to find its
targets), and `//:workspace-cargo-files` gathers them for the whole workspace, with the root `Cargo.toml` and
`Cargo.lock`. Six tests that were left out because they read other crates run under Bazel unchanged: `tddy-core`'s three
`*_shape` tests, `tddy-daemon-extensions`' two `*_is_a_satellite` tests (which run the toolchain's `cargo metadata` over
the workspace) and `tddy-remote-shell`'s `one_ssh_spawn_site`. See [bazel.md](../bazel.md).
