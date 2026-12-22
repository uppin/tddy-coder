# 2026-12-20 — The new-session modal hands its start off to the Progress tab

**Type:** Feature
**PR:** [#1291](https://github.com/uppin/tddy-coder/pull/1291) (`#start-tab` 7/8)

`useNewSessionModalStart` streams the start through the hand-off store (`handedOffStarts.tsx`:
`HandedOffStartsProvider`, `useHandOffStart`, `useHandedOffStart`, `useRetryHandedOffStart`) and
closes the modal on `started`; the store drains the stream, settles the outcome
(`succeeded` / `branchConflict` / `missingTmux` / `failed`) and runs the Shell follow-up.
`isMissingTmuxRefusal` lives in `lib/startRefusals.ts`. A Coding start naming a branch sends
`onBranchConflict: "reject"`. Detail:
[start-progress.md](../start-progress.md) § Handed-off starts (the modal).
