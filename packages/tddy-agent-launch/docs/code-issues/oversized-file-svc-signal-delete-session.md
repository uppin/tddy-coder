# oversized-file: svc_signal_delete_session

**Location:** `packages/tddy-agent-launch/src/svc_signal_delete_session.rs`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 541 → 680 production lines (+139 by `#hard-stop` 1/5, PR #1189: the
termination-task routing — `terminate_session_dir`, the `ALREADY_GONE` path and the
`StopCause` dispatch)
**Restructure:** required — a split of the signal/delete termination routing from the
per-cause dispatch, a `/code-restructuring` job of its own
**Status:** Open — regressed 2026-12-26 (742 → 744, #1375)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-11 | 541 → 680 | first detection, at the gate; #1189 routes every per-session stop through the `terminate_session` task here |
| 2026-12-11 | 680 → 740 | re-measured at #1192's (`#hard-stop` 2/5) wrap gate: +60 for the capture step (`CaptureStep` build, `announce`, `capture: None` for caller SIGKILL). Worse, still deferred — n3 touches this file, so the split waits for the post-stack follow-up |
| 2026-12-18 | 740 → 736 | **better by 4** in #1246 (`#session-isolation` 4/5): exit/delete removal takes the pointer and wrapper from the session dir instead of the worktree. Better, not clean — the file stays over budget and the split still waits for the post-stack follow-up (the dependent #1247 touches it too) |
| 2026-12-26 | 742 → 744 | grew by 2 in #1375 (`#flat-deps` 5/15): `OsCapturer` carries the process reader. Not split: this host has no cargo for the restructure engine |
| 2026-12-26 | 744 → 745 | **worse** by 1: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 745 | unchanged (745 → 745): touched by `#flat-deps` 9/15 (#1379) (arguments of calls that now take the `Fs` port). Still over budget |
| 2026-12-26 | 746 | **worse** by 1 (745 → 746): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 747 | **worse** by 1 (746 → 747): `#flat-deps` 14/15 (#1384), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 726 | **better** by 21 (747 → 726): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-30 | 733 → 736 | **worse** by 3 in #1588: the deletion call passes `AsUserDeletion` with the worktree removal. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-worktree-removal-injection-grew-oversized-files.md) |
| 2026-12-30 | 736 → 734 | **better** by 2 in #1615 (`#flat-t4` 40): the stop clones the capturer the launch ports hold instead of building one. Still over budget |
| 2026-12-31 | 734 → 760 | **worse** by 26 in #1635 (`#flat-t4` 23b): the delete asks for the worktree operations before it ends a process or calls a peer. Split not done: the node adds only injection |
| 2026-12-31 | 760 → 761 | **worse** by 1 in #1641 (`#flat-t4` 70): the delete passes the session records. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-31-flat-t4-n70-oversized-files.md) |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff
--name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`). The file was
already at 541 lines before this PR; the termination routing grew it by 139.

## Why it matters here

This file is the stop funnel — Terminate, SIGTERM/SIGKILL, Delete and project delete all
pass through it. Per-PR growth is invisible in a diff review; at this size each new
stop cause lands as another branch and the file keeps absorbing them.

## What would close it

A deliberate split — the per-cause dispatch (`StopCause` routing, the already-gone
answers) out of the task-spawning core — as a `/code-restructuring` job of its own.
Deferred here: nodes further up the `#hard-stop` stack (n2 inserts its capture into this
file's task path) touch this file, so splitting it now would cascade conflicts through
their diffs. Defer to a follow-up branch after the stack lands.

## Verified by hand

2026-12-11 — measured directly at the gate (command above); the count is production
lines to the first `#[cfg(test)]`. Not re-derived by an analyzer.
