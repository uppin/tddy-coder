# 2026-12-31 — Two oversized files grown by injecting the session records

**Category:** Deferred refactor
**Source:** PR #1641 (`#flat-t4` 70) — `/pr-wrap` step 3.5, file-length gate

Both files were already over the 500-production-line budget. #1641 only passes the injected ports
through them; a split in the same PR would bury the port diff under moves.

| File | Production lines |
|---|---|
| `packages/tddy-agent-launch/src/svc_signal_delete_session.rs` | 760 → 761 |
| `packages/tddy-agent-launch/src/opencode_cli_spawn.rs` | 565 → 567 |

The seams are in each file's `oversized-file-*.md` code-issue record.
