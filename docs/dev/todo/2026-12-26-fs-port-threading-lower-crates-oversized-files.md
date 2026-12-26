# 2026-12-26 — Files over the length budget grew when the lower crates took the filesystem port

**Category:** Deferred from `#flat-deps` 6/15 (#1376)
**Source:** `/pr-wrap` step 3.5 file-length gate, production lines counted to the first `#[cfg(test)]`

No file crossed the 500-line budget in this change; these were over it already and grew by the port
argument. None is split: the host that built the change runs Bazel only, so the restructure engine
(rust-analyzer over cargo) could not run, and later nodes of the `fs-contract` stack pass the port
through more of the same callers.

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-coder/src/run.rs` | 2,375 → 2,378 | `oversized-file-run.md` |
| `packages/tddy-toolcall/src/toolcall/listener.rs` | 868 → 875 | `oversized-file-listener.md` |
| `packages/tddy-sandbox-cgroups/src/lib.rs` | 806 → 807 | `oversized-file-lib.md` |
| `packages/tddy-daemon-sandbox/src/workspace_tool_sandbox.rs` | 739 → 743 | `oversized-file-workspace-tool-sandbox.md` |
| `packages/tddy-session-split/src/service_util.rs` | 657 → 659 | `oversized-file-service-util.md` |
| `packages/tddy-session-worktree/src/worktree.rs` | 587 → 593 | `oversized-file-worktree.md` |
| `packages/tddy-build/src/executor.rs` | 507 → 517 | `oversized-file-executor.md` |

Split them after the `fs-contract` stack lands.
