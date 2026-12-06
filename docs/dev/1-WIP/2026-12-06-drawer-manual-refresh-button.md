# Changeset: The sessions drawer's manual refresh button — a stop-gap for a quiet watch

**Date**: 2026-12-06
**Status**: 🚧 In Progress
**Type**: Feature

## Affected Packages

- `tddy-session-web`

## Related Feature Documentation

- [docs/ft/web/session-drawer.md](../../ft/web/session-drawer.md)

## Summary

A small manual refresh button beneath the sessions drawer's session list. Clicking it triggers the
same repair `SessionManager.refresh()` performs under an open watch — the watch is reopened and its
fresh snapshot reconciles the list — while the button shows a spinner and is disabled until the
repair settles.

**This is a temporary stop-gap**, marked `TODO(temporary)` in `SessionDrawer`: it is to be removed
once the `WatchSessions` feed is proven reliable. The operator declined the quiet-stream watchdog
fallback; the feed's root cause is to be fixed instead
([docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md](../../dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md)).

## Background

The watch-repair changeset (2026-12-06, "the drawer's list repairs its watch") gave the drawer's
list a reconciliation path — but only when a repair is *asked for*. A visible tab whose stream
stalls with no session action still stands still. The bounded quiet-stream watchdog that would
close that gap is a fallback, and the operator declined it: the feed must be made flawless, which
is separate work. Until then the operator gets a manual trigger for the repair that already exists.

## Scope

- [ ] A refresh icon button beneath the drawer's session list (`SessionDrawer`), marked
      `TODO(temporary)`.
- [ ] Clicking it triggers `SessionManager.refresh()`'s watch repair; the button shows a spinner
      while the repair runs and is disabled meanwhile.
- [ ] `SessionManager.refresh()`'s watch-path promise settles when the reopened watch's snapshot is
      applied (or the reopened watch fails) — the documented "resolves once this pull has settled
      into the store" contract, which the watch path did not honor (it resolved immediately).
- [ ] TODO doc updated: the watchdog is rejected by the operator; the root cause is to be fixed;
      the button is the stop-gap.

## Technical Changes

**State A**: No manual trigger for the watch repair — only the `requestSessionsRefresh` bridge (a
session created, closed, terminated or bulk-deleted) and a tab re-show reopen the watch.
`SessionManager.refresh()` under a watch returned `Promise.resolve()` immediately after closing and
reopening, so a caller could not observe the repair.

**State B**: `SessionDrawer` renders a refresh button beneath the list when given
`onManualRefresh`; `SessionsDrawerScreen` wires it to the manager's `refresh()` through
`useSessionsDrawerSessionList`. The button holds a local in-flight state fed by the repair's
promise. `SessionManager.refresh()`'s watch path resolves when the reopened watch applies its
snapshot, when it fails, when it ends, when the host is `Unimplemented`, or when the watch is
closed again — never hangs on a quiet reopened stream.

## Implementation Milestones

- [ ] Red: `SessionsDrawerManualRefresh.cy.tsx` — clicking the button reopens the watch and the
      list reconciles; the spinner shows and the button is disabled while the repair is held in
      flight.
- [ ] Red: `sessionManager.test.ts` — a repair's promise settles only when the fresh snapshot is
      applied; it settles when the reopened watch fails.
- [ ] Green: implement the button, the wiring and the settle semantics.

## Acceptance Tests

- `packages/tddy-session-web/src/sessionManager.test.ts` — repair-promise settle semantics.
- `packages/tddy-session-web/cypress/component/SessionsDrawerManualRefresh.cy.tsx` — the button
  reopens the watch, the list reconciles, the spinner/disabled behavior while in flight.

## Technical Debt & Production Readiness

- The button itself is the recorded debt: `TODO(temporary)` in `SessionDrawer`, to be removed once
  the `WatchSessions` feed is proven reliable.

## Decisions & Trade-offs

- Watchdog declined by the operator (fallback policy); the button is the consented stop-gap.
- The repair promise settle semantics were brought in line with `refresh()`'s documented contract
  rather than tracking the in-flight state in the UI by watching list changes — array-identity
  watching would be racy and any event would clear the spinner.

## Validation Results

(pending)

## References

- `docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`
- `packages/tddy-session-web/docs/changesets/2026-12-06-drawer-list-repairs-its-watch.md`
