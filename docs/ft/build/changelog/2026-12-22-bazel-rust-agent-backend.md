# 2026-12-22 — Bazel builds agent-backend, coding-agent-specs and workflow-engine

`tddy-agent-backend`, `tddy-coding-agent-specs` and `tddy-workflow-engine` build under Bazel, with 52
test targets giving the same results as under cargo. Left on cargo only, each named in its crate's TODO:
seven `tddy-agent-backend` integration tests (child processes, workspace binaries, git, or a stub
executable the test writes), three `tddy-workflow-engine` integration tests plus its in-crate tests
(`tddy-testing-commons`), and one `tddy-coding-agent-specs` in-crate test that depends on JSON key order.
See [bazel.md](../bazel.md).
