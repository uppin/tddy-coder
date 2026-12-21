# 2026-12-22 — Bazel builds the wave-1 leaf crates

`tddy-askpass`, `tddy-automations`, `tddy-codegen`, `tddy-demo-tui`, `tddy-limits`, `tddy-users-file`
and `tddy-workspace-bins` build under Bazel, and their tests run there with the same results as under
cargo (12 test targets). Two tests that run a workspace binary stay on cargo only, each named in a
TODO. See [bazel.md](../bazel.md).
