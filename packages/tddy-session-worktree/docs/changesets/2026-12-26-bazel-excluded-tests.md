# 2026-12-26 — Bazel runs the tests that were left out

**Type:** Architecture

`branch_worktree_intent_acceptance` runs under Bazel: the `remote.proto` it reads with `include_str!` is
`test_compile_data`.
