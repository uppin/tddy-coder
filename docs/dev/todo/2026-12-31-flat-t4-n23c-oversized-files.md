# 2026-12-31 — Two oversized files grown by injecting the worktree file reads

**Category:** Deferred refactor
**Source:** PR #1636 (`#flat-t4` 23c) — `/pr-wrap` step 3.5, file-length gate

Both files were already over the 500-production-line budget. #1636 adds only the injection of the
`WorktreeFiles` port to them; a split in the same PR would bury the port diff under moves.

| File | Production lines |
|---|---|
| `packages/tddy-session-files/src/service.rs` | 622 → 628 |
| `packages/tddy-session-lifecycle/src/connection_service/svc_host_builders.rs` | 513 → 523 |

The seams are in each file's `oversized-file-*.md` code-issue record. `tddy-tool-engine`, already over
the package limit, also grew by 25 production lines (11,783 → 11,808).
