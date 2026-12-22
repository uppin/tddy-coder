# 2026-12-22 — Bazel runs the tests that spawn child processes

Fifteen integration tests that were left out of Bazel because they spawn a child process run there: `tddy-task`, `tddy-metrics`,
`tddy-metrics-store`, `tddy-process-capture` (four), `tddy-remote-shell` (three), `tddy-agent-backend` (two) and `tddy-sandbox-cgroups`
(three, Linux-only, so compile-only on macOS). Fourteen ran unchanged. One, which runs a shell stub it writes under a short deadline, flaked
in the darwin sandbox and runs outside it through the new `test_tags` option of `tddy_rust_crate`. See [bazel.md](../bazel.md).
