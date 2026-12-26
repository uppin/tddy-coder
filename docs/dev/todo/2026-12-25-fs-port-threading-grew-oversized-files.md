# 2026-12-25 — Files already over the length budget grew with the filesystem port argument

**Category:** Deferred from `#flat-deps` 1/15 (#1371)
**Source:** `/pr-wrap` step 3.5 file-length gate, production lines counted to the first `#[cfg(test)]`

No file crossed the 500-line budget in this change; these were over it already and grew by the new
`Fs` argument. None is split: the host that built the change runs Bazel only, so the restructure
engine (rust-analyzer over cargo) could not run, and later `#flat-deps` nodes edit several of them.

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-tui/src/view_state.rs` | 958 → 1,001 | `oversized-file-view-state.md` |
| `packages/tddy-credentials/src/sessions.rs` | 506 → 530 | `oversized-file-sessions.md` |
| `packages/tddy-presenter/src/presenter/workflow_runner.rs` | 1,041 → 1,049 | `oversized-file-workflow-runner.md` |
| `packages/tddy-sandbox-app/src/spawn.rs` | 684 → 690 | `oversized-file-spawn.md` |
| `packages/tddy-sandbox-cgroups/src/lib.rs` | 800 → 806 | `oversized-file-lib.md` |
| `packages/tddy-coder/src/run.rs` | 2,372 → 2,375 | `oversized-file-run.md` |
| `packages/tddy-tui/src/virtual_tui.rs` | 961 → 963 | `oversized-file-virtual-tui.md` |
| `packages/tddy-session-files/src/context_files.rs` | 536 → 537 | `oversized-file-context-files.md` |

Split them after the `fs-contract` stack lands.
