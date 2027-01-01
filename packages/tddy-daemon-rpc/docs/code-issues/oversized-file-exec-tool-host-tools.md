# oversized-file: host_tools.rs

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/host_tools.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1239 (`#host-launch` 5/5);
measured to the first `#[cfg(test)]`
**Metrics:** **503 production lines** (463 on the stack base `1ea12d57`) · budget 500 · just over
**Restructure:** not designed — the worktree-scope put/get handlers
(`put_host_worktree_launch_script`, `get_host_worktree_launch_scripts`) beside the host-scope
handlers they mirror are the obvious seam
**Status:** Open — pushed past 500 by #1239 (+40); split deferred to a follow-up after the
`#host-launch` stack lands, per the operator ruling (no splits in this streak) —
**unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 463 → 503 | #1239: the worktree-scope put/get RPC handlers, mirroring the host-scope ones. Not split: operator ruling defers all splits in this streak |
| 2026-12-31 | 507 → 510 | **worse** by 3 in #1656 (`#flat-t4` 53): the host tools hold the roster's port and import its api. Split not done: the node adds only injection |

## What would close it

A measured production-line count at or below 500, by moving the worktree-scope handlers beside
the host-scope handlers they mirror (one shared put/get core parameterised by scope), leaving
only the port dispatch in the parent.
