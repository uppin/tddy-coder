# 2026-12-22 — Bazel builds seven domain library crates

`tddy-log`, `tddy-graph`, `tddy-workflow`, `tddy-agent-skills`, `tddy-credentials`,
`tddy-code-analysis` and `tddy-usage` build under Bazel, with their unit and integration tests (28
test targets) giving the same results as under cargo. No test is left out. See [bazel.md](../bazel.md).
