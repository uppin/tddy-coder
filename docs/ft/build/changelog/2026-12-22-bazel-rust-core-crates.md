# 2026-12-22 — Bazel builds tddy-core, presenter, tui, ssh-key and sandbox-recipes

`tddy-core`, `tddy-presenter`, `tddy-tui`, `tddy-ssh-key` and `tddy-sandbox-recipes` build under Bazel, with 24
test targets giving the same results as under cargo. Left on cargo only: three `tddy-core` architecture tests
that read the manifests and sources of a dozen sibling crates, recorded in the crate's TODO. This is the last
node of the `#bazel-rust` streak. See [bazel.md](../bazel.md).
