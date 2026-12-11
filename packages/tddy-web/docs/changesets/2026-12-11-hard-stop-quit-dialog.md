# 2026-12-11 — A shutdown dialog with progress and Force quit

**Type:** Feature
**PR:** [#1199](https://github.com/uppin/tddy-coder/pull/1199) (`#hard-stop` 5/5)

`src/app/shutdown/ShutdownDialog.tsx` (new): rendered while shutdown progress events arrive — a
non-dismissable modal with a `role="progressbar"` element (`aria-valuenow` stopped,
`aria-valuemax` total), the "N of M agents stopped" summary, a collapsed-by-default list with one
row per remaining task (session label · step), and a Force quit button calling
`bridge.forceQuit()`. Mounted once by the app shell, outside the auth gate. Covered by
`cypress/component/ShutdownDialog.cy.tsx` (3 pass) with a page-object and test ids.
