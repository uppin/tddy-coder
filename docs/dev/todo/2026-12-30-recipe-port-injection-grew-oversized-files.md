# Injecting the workflow-recipe ports grew three over-budget files

**Status:** Open
**Recorded:** 2026-12-30, PR #1605 (`#flat-t4` 37), `/pr-wrap` file-length gate

- `packages/tddy-daemon/src/runtime/mount_host.rs`: 621 → 632 production lines
- `packages/tddy-tools-cli/src/main.rs`: 532 → 537 production lines
- `packages/tddy-session-lifecycle/src/test_util.rs`: 621 → 625 production lines

All budgets are 500. The growth is port injection; each split is a restructuring job of its own, recorded
in each crate's `docs/code-issues/`.
