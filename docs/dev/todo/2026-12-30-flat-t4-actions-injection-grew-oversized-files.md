# Injecting the action runtime grew five over-budget files

**Status:** Open
**Recorded:** 2026-12-30, PR #1592 (`#flat-t4` 27), `/pr-wrap` file-length gate

- `packages/tddy-build/src/executor.rs`: 517 → 529 production lines
- `packages/tddy-daemon/src/runtime/mount_host.rs`: 602 → 622 production lines
- `packages/tddy-coder/src/run.rs`: 2,349 → 2,352 production lines
- `packages/tddy-sandbox-app/src/main.rs`: 1,037 → 1,044 production lines
- `packages/tddy-tools-cli/src/main.rs`: 529 → 532 production lines

All budgets are 500. The growth is port injection; each split is a restructuring job of its own, recorded
in each crate's `docs/code-issues/`.
