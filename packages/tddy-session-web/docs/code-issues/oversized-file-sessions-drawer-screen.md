# oversized-file: SessionsDrawerScreen

**Location:** `packages/tddy-session-web/src/SessionsDrawerScreen.tsx`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 561 → 570 production lines (this PR's growth: the resume retry notice wiring, ~9 lines)
**Restructure:** required — a split into drawer-screen composition units, `/code-restructuring` territory
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 561 → 570 | first detection, at the gate; the PR that crossed it grew it by 9 lines of wiring |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff
--name-status -M <merge-base>..HEAD`, no `#[cfg(test)]` split applies to TSX). The file was
already at 561 lines before this PR; the resume retry cycle's notice render and
`resumeInFlight` prop took it to 570.

## Why it matters here

The screen is the drawer's composition root — it mounts the drawer list, detail pane, panes,
notices, dialogs and every hook that feeds them. Per-PR growth is invisible in a diff review;
at this size every new surface (the resume retry notice is the latest) lands as another
destructured binding and another conditional block, and the file keeps absorbing them.

## What would close it

A deliberate split — extract the notice strip (pane error, resume notice, start notice,
resume retry notice) into a `SessionsDrawerNotices` composition, and the pane-action wiring
into its own hook module — as a `/code-restructuring` (TypeScript: hand-split under the same
discipline) job of its own. Deferred here by the operator's standing instruction for this work
item (n59): no restructuring or file splits — record deferrals instead.

## Verified by hand

2026-12-06 — measured directly at the gate (command above); the count is the whole file, no
test section to exclude. Not re-derived by an analyzer.
