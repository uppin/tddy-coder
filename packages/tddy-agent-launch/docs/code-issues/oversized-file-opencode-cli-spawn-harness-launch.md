# oversized-file: harness_launch.rs

**Location:** `packages/tddy-agent-launch/src/opencode_cli_spawn/harness_launch.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1238 (`#host-launch` 4/5);
measured to the first `#[cfg(test)]`
**Metrics:** **587 production lines** (638 on the stack base `1ea12d57`; 594 on `357fe826d`) ·
budget 500 · 1.31× over
**Restructure:** not designed — the one-call manifest-env install block
(`launch_through_the_host_script`) and the legacy remote-command install block are the obvious
seams
**Status:** Open — already over on the base, grown +15 by #1239 (+44 by #1238 before it); split
deferred to a follow-up after the `#host-launch` stack lands (n3 owns the one-call seam this
file builds, and the operator ruling defers all splits in this streak) — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 594 → 638 | #1238: the per-session shim install on both launch paths (manifest env for one-call, remote-command env for legacy) with the `PATH` prepend. Not split: n5 works the same manifest seam (stack rule), operator ruling defers splits |
| 2026-12-14 | 638 → 653 | #1239: the start and resume carry the worktree set in the manifest both paths install. Not split: n3 owns the one-call seam, operator ruling defers splits |
| 2026-12-18 | 653 → 674 | #1246 (`#session-isolation` 4/5): the one-call manifest carries the session pointer and wrapper as absolute target paths. Not split: the dependent #1247 touches this file, so the split waits for the post-stack follow-up |
| 2026-12-20 | 584 → 585 | #1270 (host-level launch script store, operator decision B): doc wording only: the launch gate and worktree scripts come from the host-level store, not a roster. The record's last row (674) predates later shrinkage; 584 is `origin/master` `c99b4d94`. Not split: the operator deferred all six on 2026-12-20 — [2026-12-20-oversized-files-grown-by-host-launch-store.md](../../../../docs/dev/todo/2026-12-20-oversized-files-grown-by-host-launch-store.md) |
| 2026-12-21 | 585 → 587 | the supervised-tabs PR (stacked on #1288): the tmux launch carries the session user's shell (`as_user`), so a supervised tmux-run agent's pane env is written by the user. Not split: a 2-line field initializer in a stacked fix; consented (orchestrator, under the standing split deferral) |
| 2026-12-26 | 558 | **better** by 29 (587 → 558): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-30 | 558 → 557 | **better** by 1 in #1599 (`#flat-t4` 29). Still over budget |

## What would close it

A measured production-line count at or below 500, by moving each launch path's shim-install
block beside the path it serves (or into a shared `shim_install` caller both paths use), leaving
only the manifest assembly in the parent.
