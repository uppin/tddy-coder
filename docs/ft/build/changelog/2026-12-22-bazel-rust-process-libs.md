# 2026-12-22 — Bazel builds the task, metrics, sandbox and other process crates

`tddy-task`, `tddy-metrics`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-acp-stub` and
`tddy-git-clone` build under Bazel, with 32 test targets giving the same results as under cargo. The
eleven tests that spawn a child process, run git or run a workspace binary stay on cargo only, each
named in its crate's TODO. See [bazel.md](../bazel.md).
