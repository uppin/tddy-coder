# 2026-12-26 — Bazel runs the tests that were left out

**Type:** Architecture

`chain_pr_base_acceptance`, `session_chain_acceptance` and `worktree_acceptance` run under Bazel. Each test
builds its repository in a `tempfile::TempDir` of its own, not at a fixed `/tmp` path.
