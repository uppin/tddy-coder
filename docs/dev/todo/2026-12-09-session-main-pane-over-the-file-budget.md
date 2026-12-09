# 2026-12-09 — SessionMainPane.tsx reaches the 500-production-line budget

**Category:** Oversized file
**Source:** `#live-truth` 5/5 ([PR #1184](https://github.com/uppin/tddy-coder/pull/1184)), `/pr-wrap` 3.5 file-length gate

`packages/tddy-session-web/src/SessionMainPane.tsx` reached **500 production lines** (490 before
#1184), at the budget. #1184 added the `reactivation` / `onRetryReactivation` props and passed them
through to the dormant Agent tab's toast — the plan places the reactivation's pane wiring there,
with no split planned for it.

The file is the session main pane's composition root (base view, tab strips, panes, inspector); a
split would follow the drawer's own pattern — extract the create-session pane wiring or the
runtime-strip composition into a sibling module. Deferred by the operator's standing rule for this
stack: no restructuring or file splits — record deferrals instead. Revisit at the next bounds sweep;
`SessionsDrawerScreen.tsx`'s larger record
(`packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md`) covers the
same composition-root pattern one level up.
