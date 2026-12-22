# 2026-12-20 — The create pane and the PR-stack dialog hand a start off to its Progress tab (#start-tab 8/8)

**Type:** Feature · **Packages:** `tddy-session-create-web`, `tddy-workqueue-web`, `tddy-session-web`, `tddy-connectrpc-testkit`, `tddy-web`, `tddy-storybook`
**PR:** [#1281](https://github.com/uppin/tddy-coder/pull/1281)

`useCreateSessionSubmit` hands its streamed start off through the hand-off store on `started`:
the `/sessions/new` pane leaves for the start's Progress tab, the PR-stack dialog closes, and
the dialog's `onCreated` runs as the success follow-up so the work queue binds its item once the
session exists. `onHandedOff` is required on the pane and the dialog; `WorkQueueView.onChildStartHandedOff`,
`SessionWorkQueueTab.onChildStartHandedOff` and `SessionMainPane.onStartHandedOff` pass it through.
The pane's in-form step list, start Cancel and post-`started` branch-conflict / missing-tmux
prompts are retired — the tab offers them. The handed-off start is labelled by the picked agent.
Per-attachment materialising progress after `started` rides the handed-off stream and renders
in the tab for the handing browser (browser option; no new host log tag). The retired specs
`CreateSessionStartProgress.cy.tsx`, `CreateSessionStartCancel.cy.tsx` and
`SessionStartAndIndexingProgress.cy.tsx` are deleted (operator-approved); their assertions live
in `SessionStartProgressTabAcceptance.cy.tsx` and the hand-off acceptances. Detail:
[packages/tddy-session-create-web/docs/changesets/2026-12-20-start-tab-pane-handoff.md](../../../packages/tddy-session-create-web/docs/changesets/2026-12-20-start-tab-pane-handoff.md),
[packages/tddy-session-web/docs/changesets/2026-12-20-start-tab-pane-handoff.md](../../../packages/tddy-session-web/docs/changesets/2026-12-20-start-tab-pane-handoff.md),
[packages/tddy-workqueue-web/docs/changesets/2026-12-20-start-tab-pane-handoff.md](../../../packages/tddy-workqueue-web/docs/changesets/2026-12-20-start-tab-pane-handoff.md);
behaviour: [docs/ft/web/session-drawer.md](../../ft/web/session-drawer.md) § Start progress.

Validation at wrap (2026-12-22): single-mode rebase onto `origin/feature/start-tab/modal-handoff`
`3ee55c6de` — clean (previously-applied modal commits skipped, no conflicts), leak check passed,
pushed with `--force-with-lease` expecting `0fb2767fa`. Unit tests: 755 pass / 0 fail across the
three touched `src` trees. Component specs singly under `xvfb-run`: `SessionStartProgressTabAcceptance`
9/9, `CreateSessionHandOffAcceptance` 4/4, `CreateSessionHandOffScreenAcceptance` 4/4,
`WorkQueueStartSessionHandOffAcceptance` 2/2. No local cargo (frontend-only node). Typecheck:
zero errors in `src/`; the `cypress/` fixture-typing errors are the pre-existing pattern shared
by untouched specs. Snapshot mode: changeset planned `frontend-only`, worktree is full (off),
diff touches no Rust.

Backlog: `2026-12-20-start-tab-attachment-progress-in-tab.md` is resolved here (browser option
implemented above) and deleted.

Code issues: no record is closed. Re-measured at wrap: `useCreateSessionPaneState.tsx`
506 → 506 (unchanged), `SessionMainPane.tsx` 512 → 515 (+3 pass-through),
`SessionsDrawerScreen.tsx` 643 → 644 (+1) — all already over the 500 budget, all stack-shared,
splits deferred to the post-stack sweep with new measurement rows in each record. The
file-length gate over the PR range lists exactly those three; every other touched non-test
file stays under 500.
