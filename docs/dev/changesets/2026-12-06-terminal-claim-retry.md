# 2026-12-06 — The terminal claim and the session resume retry instead of going quiet (n59)

**Type:** Bug Fix

Work item n59. Three defects in `tddy-terminal-web`'s `useTerminalControl` combined into the
session view showing "Controlled by another screen" with an empty screen id and a "Claim
terminal" button that seemed to do nothing until a reload: the auto-claim swallowed its error,
made one attempt and never retried, and the lease watch ended quietly with no re-subscribe;
claim RPCs had no timeout. `tddy-session-web`'s toast could not tell "held by someone" from
"my claim failed", and the Resume button neither spun while a resume ran nor retried a failure.

- **tddy-terminal-web**: the auto-claim loops while nobody holds the lease (`steal:false`,
  capped exponential back-off 1 s → 30 s with jitter, stopped by a named holder, restarted on
  session change, reconnect or a free-lease report from the feed); every claim RPC is bounded
  by a 10 s timeout; the lease watch re-subscribes with the same back-off when its stream ends.
  The shared helper is `src/lib/retryBackoff.ts` (`retryBackoffMs`).
- **tddy-session-web**: the toast says the claim's failure while nobody holds the lease and
  names the holder only when one exists; the Resume button spins and is disabled while a resume
  runs, and a failed resume retries on the same back-off with the current error, a countdown
  and a Cancel (`resumeRetryCycle.ts`, `ResumeButton.tsx`, `ResumeRetryNotice.tsx`).

Both retries' Cypress component tests (`TerminalClaimRetry.cy.tsx`,
`SessionResumeRetry.cy.tsx`) pin the cadence exactly with `cy.clock` over in-memory backends
(`terminalClaimBackend.ts`) — a scripted claim daemon that fails, hangs, then answers.

Feature: [docs/ft/web/session-drawer.md](../../ft/web/session-drawer.md) § Terminal Control,
§ Resume — spinner and retry cycle.
