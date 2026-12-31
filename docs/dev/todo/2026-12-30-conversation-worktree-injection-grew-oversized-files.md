# Injecting the conversation worktrees and session mirrors grew over-budget files

**Status:** Open
**Recorded:** 2026-12-30, `#flat-t4` 49, `/pr-wrap` file-length gate

- `packages/tddy-daemon/src/runtime/mount_host.rs`: 641 -> 647 production lines
  (`build_session_host`: 98 -> 104 lines)
- `packages/tddy-daemon-rpc/src/exec_tool/ports.rs`: 523 -> 531 production lines
- `packages/tddy-session-agents/src/session_agent_clone.rs`: 1176 -> 1181 production lines
- `packages/tddy-session-lifecycle/src/test_util.rs`: 625 -> 637 lines

All file budgets are 500. The growth is port injection; each split is a restructuring job of its own, recorded
in each crate's `docs/code-issues/`.
