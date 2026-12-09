# 2026-12-09 — The drawer's indicator and grouping follow `SessionEntry.liveness`

**Type:** Feature · `#live-truth` 4/5, PR [#1183](https://github.com/uppin/tddy-coder/pull/1183)

- `livenessOf` (`src/utils/sessionLiveness.ts`) resolves a listing's `SessionLiveness`, mapping an
  `UNSPECIFIED` listing (an older peer) from `isActive` — marked
  `TODO(remove once every daemon sends liveness)`, the compat mapping the operator consented to on
  2026-12-07.
- `sessionIndicatorFor` (`src/lib/sessionIndicator.ts`) decides liveness first: `UNREACHABLE` →
  `"unreachable"`, `WAS_LIVE` → `"was-live"`, `STOPPED` → `"disconnected"`, then the existing
  elicitation → attention → blink-window rules for a live session.
- `SessionIndicatorDot.tsx` draws the hollow green ring (`was-live`) and the broken-connection icon
  (lucide `Unplug`, `unreachable`) in both the dot and the house shape, each with its tooltip and
  accessible label.
- `connectionStatusForSession` (`src/utils/connectionStatusForSession.ts`) gains the two tokens and
  `isLiveStatus`; the Active/Remaining partition (`src/utils/sessionStackGroups.ts`) routes every
  non-stopped state into Active unchanged (`!== "disconnected"`), and the close × stays on all three.
- `isDormant` (`src/sessionBaseView.ts`) reads `!isLiveStatus(...)`, so a was-live or unreachable
  session keeps the dormant pane and Resume.
- The orchestrator painting rule (`src/useSessionsDrawerSessionList.ts`) counts `LIVE` children
  only; a painted orchestrator is made live as a whole (`isActive` plus `liveness`) so every
  liveness-derived reading of it agrees.

Tests: `sessionIndicator.test.ts`, `sessionStackGroups.test.ts`, `sessionBaseView.test.ts`
(unit) and `SessionDrawerLivenessIndicators.cy.tsx` (component, 4 scenarios).
