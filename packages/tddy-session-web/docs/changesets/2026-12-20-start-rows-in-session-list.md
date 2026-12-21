# 2026-12-20 — A starting session shows in the session list at once

**Type:** Feature
**PR:** [#1277](https://github.com/uppin/tddy-coder/pull/1277) (`#start-tab` 4/8)

`SessionManager` lists starts beside sessions (`sessionStarts.ts`: snapshot, `startUpsert`,
`startRemoved`, `addOptimisticStart`, `removeStart`; the watch opens with `includeStarts: true`), and
the drawer renders each as a `SessionStartRow` in its project group — running (spinner + latest
line), failed/cancelled (error + × dismissing it on its host, a refusal shown on the row), succeeded
(Ready) — until its session is listed; the collapsed strip shows a dot per start. Covered by
`SessionsDrawerStartRowsAcceptance.cy.tsx` 9/9 on CI (web shard 1, 817/817) and 31 unit tests
(`sessionStarts.test.ts`, `sessionManager.test.ts`).

File-length notes: `SessionDrawer.tsx` 449 → 518 was split in this PR — the start dots, group rows,
**Other** group and dismiss state moved to `SessionDrawerStarts.tsx`, leaving `SessionDrawer.tsx` at
480. `SessionsDrawerScreen.tsx` 593 → 601 (wiring only) stays open in
`docs/code-issues/oversized-file-sessions-drawer-screen.md`: later nodes of this stack
([#1280](https://github.com/uppin/tddy-coder/pull/1280),
[#1281](https://github.com/uppin/tddy-coder/pull/1281)) also touch that file, so its split is
deferred to the post-stack sweep.
