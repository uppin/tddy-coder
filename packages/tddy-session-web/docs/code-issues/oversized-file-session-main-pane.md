# oversized-file: SessionMainPane

**Location:** `packages/tddy-session-web/src/SessionMainPane.tsx`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 510 → 512 production lines (+2 by `#hard-stop` 1/5, PR #1189: the
Terminating pending-state prop)
**Restructure:** required — a split of the pane composition from the termination-state
wiring, a hand-split (TypeScript) job of its own
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-11 | 510 → 512 | first detection, at the gate; #1189's pending-state prop grew it by 2 lines |
| 2026-12-22 | 512 → 515 | #1281 (`#start-tab` 8/8) wrap re-measure: the `onStartHandedOff` pass-through only (+3). Stack-shared file; split stays deferred to the post-stack sweep |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff
--name-status -M <merge-base>..HEAD`; no `#[cfg(test)]` split applies to TSX). The file
was already at 510 lines before this PR.

## What would close it

A deliberate split of the pane composition from the termination-state wiring.
Deferred here by the standing instruction for this work item: no restructuring or file
splits — record deferrals instead (see `oversized-file-sessions-drawer-screen.md`).
Defer to a follow-up branch after the `#hard-stop` stack lands.

## Verified by hand

2026-12-11 — measured directly at the gate (command above); the count is the whole
file. Not re-derived by an analyzer.
