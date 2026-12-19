# oversized-file: launch_manifest.rs

**Location:** `packages/tddy-agent-launch/src/launch_manifest.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1239 (`#host-launch` 5/5);
measured to the first `#[cfg(test)]`
**Metrics:** **583 production lines** (531 on the stack base `1ea12d57`) · budget 500 · 1.17× over
**Restructure:** not designed — the worktree-set carriage (`worktree_scripts_for_launch` and the
manifest fill sites) beside the one-call manifest assembly is the obvious seam
**Status:** Open — pushed past 500 by #1239 (+52); split deferred to a follow-up after the
`#host-launch` stack lands, per the operator ruling (no splits in this streak) —
**unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 531 → 583 | #1239: the worktree script set travels in the one-call manifest (`worktree_scripts_for_launch`, plus the manifest and example fill sites). Not split: operator ruling defers all splits in this streak |
| 2026-12-18 | 583 → 613 | #1246 (`#session-isolation` 4/5): the manifest honors `executable` file entries and absolute target paths for the session pointer and wrapper (`manifest_file_of_session_pointer`). Not split: the dependent #1247 touches this file, so the split waits for the post-stack follow-up |

## What would close it

A measured production-line count at or below 500, by moving the worktree-set resolution beside
the manifest fill sites that consume it (or into its own `worktree_manifest` module), leaving
only the one-call manifest assembly in the parent.
