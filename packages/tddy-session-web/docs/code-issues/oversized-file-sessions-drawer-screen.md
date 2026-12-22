# oversized-file: SessionsDrawerScreen

**Location:** `packages/tddy-session-web/src/SessionsDrawerScreen.tsx`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 561 → 570 → 572 → 593 → 601 → 620 production lines (this file keeps absorbing per-PR wiring: the resume
retry notice grew it 9 lines, the manual-refresh prop wiring 2 more, the click-to-reactivate wiring 20, the Terminating pending-state prop 1 more)
**Restructure:** required — a split into drawer-screen composition units, `/code-restructuring` territory
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 561 → 570 | first detection, at the gate; the PR that crossed it grew it by 9 lines of wiring |
| 2026-12-06 | 570 → 572 | the manual refresh button's wiring (`manualRefresh` from the session-list hook, the `onManualRefresh` prop) — +2 lines; still deferred by the standing instruction below |
| 2026-12-09 | 572 → 592 | the click-to-reactivate wiring (#1184): the `useSessionReactivation` call with its ensure runner, and the main entry's select-then-ensure handler — +20 lines; still deferred by the standing instruction below |
| 2026-12-11 | 592 → 593 | the Terminating pending-state prop (#1189): the terminate-action pending wiring — +1 line; still deferred by the standing instruction below |
| 2026-12-20 | 593 → 601 | start-rows wiring (#1277): `starts`/`removeStart` from the session-list hook, the dismiss hook, three props — +8 lines; unchanged, split still deferred: later stack nodes (#1280, #1281) also touch this file, so it is recorded for the post-stack sweep |
| 2026-12-21 | 600 → 620 | progress-tab wiring (#1279), re-measured at its [W] gate (the base tip carries 600 by `awk END{NR}`): `handleOpenStart`/`handleStartReady`/`handleStartDismissed`, the start route's navigation, two detail-pane props — +20 lines; unchanged, split still deferred: later stack nodes (#1283, #1280, #1281) also touch this file, so it is recorded for the post-stack sweep |
| 2026-12-22 | 620 → 643 | modal-handoff wiring (#1291), re-measured at its [W] gate: `HandedOffStartsProvider`, `handleHandedOff`/`handleNotice`, three detail-pane props — +23 lines; split still deferred: the dependent node (#1281) also touches this file, so it is recorded for the post-stack sweep |
| 2026-12-22 | 643 → 644 | pane-handoff wiring (#1281) wrap re-measure: +1 line passing the hand-off handler down; split still deferred to the post-stack sweep |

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
item: no restructuring or file splits — record deferrals instead.

## Verified by hand

2026-12-06 — measured directly at the gate (command above); the count is the whole file, no
test section to exclude. Not re-derived by an analyzer.
