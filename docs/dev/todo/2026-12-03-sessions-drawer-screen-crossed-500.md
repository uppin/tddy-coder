# 2026-12-03 — SessionsDrawerScreen crossed 500 production lines

**Category:** Oversized file
**Detected:** 2026-12-03 — `/pr-wrap` step 3.5 file-length gate on PR #1104 (`#target-key` 3/3), production lines counted to the end of the file
**Metrics:** **510 production lines** · budget 500 · **1.02× over**
**Thresholds breached:** length 510 > 500
**Restructure:** not designed
**Status:** Open — deferred with the operator's consent to a follow-up branch after the `#target-key` stack lands

**Verified:** ⚠ **not hand-verified** — the line count is machine-measured

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-03 | 498 → 510 | PR #1104 (`#target-key` 3/3) pushed it past 500: the resume's passphrase slot mount (the `resuming` state read out of `useSessionsDrawerPaneActions` and the `StartPassphrasePrompt` mount, +12). No stack neighbour touches the file; the split was deferred on the operator's consent because a screen split mid-stack risks the pane's Cypress surface for a line-count breachment of 2% |

## What would close it

Split the screen by hand (TypeScript, mechanical, no behaviour change): the delete-selection block
(`useSessionsDrawerDeleteSelection` wiring and `CloseSessionDialog`/bulk-delete JSX), the session
closes wiring, and the passphrase-slot mount each become a child component under `src/`, with the
props they need passed in. Green baseline before and after: the drawer's Cypress specs.
