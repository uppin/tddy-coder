# 2026-12-20 — A starting session opens on its Progress tab

**Type:** Feature
**PR:** [#1279](https://github.com/uppin/tddy-coder/pull/1279) (`#start-tab` 5/8)

`/sessions/start/<taskId>?host=<id>` renders `SessionStartView` in the detail pane: Progress
active, Agent disabled ("Appears when the session is ready"), the steps folded by
`startProgressFromLog` (`tddy-session-create-web`, from the start task's `start.step` /
`start.clone` / `start.end` tagged lines, whose `tag` now reaches the view through
`tddy-workspace-web`'s `useTaskLog`), every log line live, Cancel, the host's passphrase prompt
while the `key_unlock` step runs, and a failed or cancelled start's error with Dismiss and a
failure-actions slot. `useSessionStart` reads the log, the task state (`GetTask`, on mount and
when the log ends — never polled), Cancel (`CancelTask`) and Dismiss (n4's
`useDismissSessionStart`) all on the host the route names. On success the view replaces its route
with `/sessions/<sessionId>`, keeping the list open, and the session is selected and attached on
that host (`handleSessionCreated(..., { replace: true, keepListOpen: true })`). A start row's
click navigates to the route; its × stops the click. Route helpers
(`sessionsDrawerPathForStart`, `parseSessionsDrawerStart`) live in `tddy-client-web`'s
`appRoutes.ts`; a Storybook story shows the view's no-longer-known state.

Covered by `SessionStartProgressTabAcceptance.cy.tsx` (9 scenarios over two in-memory hosts),
`appRoutes.test.ts` (3) and `startProgressFromLog.test.ts` (5); unit suites at wrap:
`tddy-client-web` 198/198, `tddy-session-create-web` 132/132, `tddy-session-web` 438/438,
`tddy-workspace-web` 78/78.

Boundary correction at wrap: the create flows that fill the failure-actions slot are n7 (#1280)
and n8 (#1281), not n6 — the changeset's `## Boundaries` line and the `failureActions` doc
comment are corrected to n7/n8.

File-length notes: `SessionsDrawerScreen.tsx` 600 → 620 (wiring only) stays open in
`docs/code-issues/oversized-file-sessions-drawer-screen.md`: later nodes of this stack
([#1283](https://github.com/uppin/tddy-coder/pull/1283),
[#1280](https://github.com/uppin/tddy-coder/pull/1280),
[#1281](https://github.com/uppin/tddy-coder/pull/1281)) also touch that file, so its split is
deferred to the post-stack sweep. No other touched file crosses 500.
