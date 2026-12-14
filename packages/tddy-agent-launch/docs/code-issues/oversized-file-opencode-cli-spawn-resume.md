# oversized-file: resume.rs

**Location:** `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1239 (`#host-launch` 5/5);
measured to the first `#[cfg(test)]`
**Metrics:** **541 production lines** (521 on the stack base `1ea12d57`) · budget 500 · 1.08× over
**Restructure:** not designed — the resume-path worktree repo-url lookup block inside
`resume_cli_harness_session` beside the manifest call is the obvious seam
**Status:** Open — already over on the base, grown +20 by #1239; split deferred to a follow-up
after the `#host-launch` stack lands (n3 owns this file's resume path — the stack rule — and the
operator ruling defers all splits in this streak) — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 521 → 541 | #1239: the resume resolves the session worktree's repository through its registered project and carries the worktree set in the manifest. Not split: stack rule plus operator ruling |

## What would close it

A measured production-line count at or below 500, by moving the repo-url lookup beside the
manifest call it feeds (one helper returning the set), leaving only the resume assembly in the
parent.
