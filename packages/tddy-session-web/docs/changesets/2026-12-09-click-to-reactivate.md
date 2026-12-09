# 2026-12-09 — Clicking a was-live or disconnected session reactivates it

**Type:** Feature

Selecting a session that is not running but should be brings it back without a second click
(`#live-truth` 5/5, [PR #1184](https://github.com/uppin/tddy-coder/pull/1184)).

- **`useSessionReactivation(selected, reactivate, ensureHome)`** (`src/useSessionReactivation.ts`)
  owns the reactivation: one per selection, keyed on the selected session's id — `RESUME_MODE_RESUME`
  for a `WAS_LIVE` selection, `RESUME_MODE_REATTACH_ONLY` for an `UNREACHABLE` one (the agent is
  never relaunched), nothing for a stopped or live one; cancelled by the next selection through an
  `AbortSignal`; `retry` re-runs a failed one. Its state (`ReactivationState`: message, folded
  `ResumeProgressState`, error, `running`) is the Resume toast's.
- **`DormantAgentTerminal`** takes `reactivation` / `onRetryReactivation` and renders that toast —
  "Resuming…" or "Reconnecting…" with the progress list, the daemon's reason and **Retry** on
  failure — while the plain "This session is not running" · Resume toast stays for a stopped
  session.
- **Pane actions** expose `reactivate` — the same `runResume` body as `resume` (attach claim,
  passphrase listening, streamed attach) in the caller's mode, rejecting with the daemon's own
  words. `useSessionAttachment.resumeSession` takes `{ mode, signal }`; a cancelled attach leaves
  the attachment as the next selection's activation left it.
- **The project main entry** (`ProjectHomeEntry` passes its `homeSessionId`) selects main at once,
  then the screen begins the ensure through the hook's `startEnsure`, so the selection starts no
  resume beside it. `useEnsureProjectHome.ensure` streams `StreamEnsureProjectHomeSession` (its
  events feed the same toast); `start` (setup/replace, with a start spec) keeps the unary
  `EnsureProjectHomeSession` and its `NOT_FOUND` → setup-pane routing. The entry's own pending and
  error displays are gone — the toast is the one surface showing a reactivation's progress.
- `resumeProgress.ts`'s progress plumbing (`ResumeProgressListener`, `resumeProgressAfter`) folds
  both the resume's and the ensure's events.

File-length gate: `SessionMainPane.tsx` reached the 500-production-line budget (490 before) and
`SessionsDrawerScreen.tsx` grew 572 → 592; both deferred by the operator's standing no-splits rule —
see `docs/dev/todo/2026-12-09-session-main-pane-over-the-file-budget.md` and the row added to
`code-issues/oversized-file-sessions-drawer-screen.md`.
