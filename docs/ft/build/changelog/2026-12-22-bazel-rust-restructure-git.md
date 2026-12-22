# 2026-12-22 — Bazel builds code-restructuring, git, session-store and test-hosts

`tddy-code-restructuring` (with its `fake_lsp` binary), `tddy-git`, `tddy-session-store` and
`tddy-test-hosts` build under Bazel, with 31 test targets giving the same results as under cargo. The 80
integration tests and 21 in-crate tests that run rust-analyzer, `cargo`, `rustfmt`, git or a workspace
binary stay on cargo only, each named in its crate's TODO. See [bazel.md](../bazel.md).
