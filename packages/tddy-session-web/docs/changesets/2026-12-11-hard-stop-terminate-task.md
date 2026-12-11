# 2026-12-11 — Terminate holds a Terminating pending state

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

The inspector's Terminate button holds the row in a Terminating… state (`disabled`) until the `signalSession`
call answers, and the call's client deadline covers the stop-answer deadline. Covered by
`SessionTerminatePending.cy.tsx` 1/1. File-length notes: `SessionMainPane.tsx` 510 → 512 and
`SessionsDrawerScreen.tsx` 592 → 593, recorded in `docs/code-issues/`, splits deferred to a post-stack follow-up.
