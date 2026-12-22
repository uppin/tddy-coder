# 2026-12-10 — NewSessionModal.tsx is over the 500-line budget

**Category:** Oversized file
**Source:** `#supervised-host` 6/7 (#1207)

`packages/tddy-session-create-web/src/NewSessionModal.tsx` was 497 lines and the start-passphrase prompt mount took it to 502. No split was made in that PR: a screen split mid-fix risks the modal's Cypress surface (the same call recorded for its sibling screens in `2026-12-03-sessions-drawer-screen-crossed-500.md`). Split it on its own when next touched.

**Re-measured 2026-12-22 (#1291, modal-handoff [W]):** 502 → 520 production lines — the modal
grew by 18 (`onHandedOff`/`onNotice` props and the start labels), so the entry stays open.
Recommendation: keep it for the post-stack sweep — the dependent node (#1281) also touches
`NewSessionModal.tsx`, so a split here would cascade into its diff.
