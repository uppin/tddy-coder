# Injecting the worktree ports grew two over-budget files

**Status:** Open
**Recorded:** 2026-12-30, PR #1588 (`#flat-t4` 23), `/pr-wrap` file-length gate

- `packages/tddy-agent-launch/src/svc_signal_delete_session.rs`: 733 → 736 production lines
- `packages/tddy-daemon/src/runtime/mount_host.rs`: 594 → 597 production lines

Both budgets are 500. The growth is three lines of port injection each; a split is a restructuring
job of its own and is recorded in each crate's `docs/code-issues/`.
