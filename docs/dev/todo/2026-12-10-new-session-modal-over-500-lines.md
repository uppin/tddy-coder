# 2026-12-10 — NewSessionModal.tsx is over the 500-line budget

**Category:** Oversized file
**Source:** `#supervised-host` 6/7 (#1207)

`packages/tddy-session-create-web/src/NewSessionModal.tsx` was 497 lines and the start-passphrase prompt mount took it to 502. No split was made in that PR: a screen split mid-fix risks the modal's Cypress surface (the same call recorded for its sibling screens in `2026-12-03-sessions-drawer-screen-crossed-500.md`). Split it on its own when next touched.
