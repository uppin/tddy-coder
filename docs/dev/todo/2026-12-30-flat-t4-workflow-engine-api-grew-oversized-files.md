# Injecting the workflow engines grew two over-budget files

**Status:** Open
**Recorded:** 2026-12-30, PR #1609 (`#flat-t4` 56), `/pr-wrap` file-length gate

- `packages/tddy-presenter/src/presenter/workflow_runner.rs`: 986 → 1004 production lines
- `packages/tddy-coder/src/run.rs`: 2356 → 2358 production lines

Both budgets are 500. The growth is port injection and its wrapping; a split is a restructuring job
of its own and is recorded in each crate's `docs/code-issues/`.
