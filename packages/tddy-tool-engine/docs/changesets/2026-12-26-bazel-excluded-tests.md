# 2026-12-26 — Bazel runs the tests that were left out

**Type:** Architecture

`start_session_args_parity`, `worktree_tools_parity` and `work_queue_vocabulary` run under Bazel, each with the
web package files it reads as `per_test_data`.
