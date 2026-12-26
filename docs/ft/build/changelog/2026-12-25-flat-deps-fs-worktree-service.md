# 2026-12-25 — A change to the disk adapter no longer rebuilds the worktree service, host service, tool engine or session files crates

**Product area:** build

The worktree service, host service, tool engine and session files crates depend on the filesystem port
(`tddy-fs-contract`) instead of on `tddy-fs`, so Bazel no longer rebuilds them when the disk adapter changes.
Behaviour is unchanged.
