# 2026-12-22 — Bazel builds actions, lsp, pty, remote-shell and the other runtime crates

`tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-metrics-store`, `tddy-process-capture`,
`tddy-pty`, `tddy-remote-shell`, `tddy-sandbox-cgroups` and `tddy-semantic-index` build under Bazel,
with 36 test targets giving the same results as under cargo. The 24 tests that spawn a child process,
run a workspace binary or need a sandbox stay on cargo only, each named in its crate's TODO. See
[bazel.md](../bazel.md).
