# Changeset: Restore the terminal viewport across reconnects and reloads

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 2 — one package, a handful of owned symbols, component + unit tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-13-term-scroll-restore-viewport-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

`tddy-terminal-web` remembers the viewer's terminal viewport — foreground pane plus distance in
lines from that pane's newest end — in `sessionStorage`, and restores it after a stream re-open
or a page reload: following-the-tip lands live at the bottom; any scrolled-up position fills
history and lands in the history page at the remembered distance. Owns:
`lib/terminalViewportPersistence.ts` (new), the page-viewport memory on `TerminalModel`, and the
restore trigger in `session/useHistoryDoubleBuffer.ts` / `TerminalSession.tsx`.

## Boundaries

- No wire, proto, or daemon change; no `tddy-session-web` change.
- Does not page the history fill (that is n2, `#term-scroll` 2/2, standalone) — restore works on
  today's full forward fill.
- Does not persist anything daemon-side or across devices/tabs; `sessionStorage` only.
- Does not change the snapshot contract, the view cap, or the manual history toggle.

## Placement

**Streak:** `#term-scroll` — n1 of 2
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it. n2's paged fill
changes only which bytes the fill transfers; this node's tests inject a history-fetcher double.

## Dependencies

None in this streak. Consumes existing published surface only: `TerminalModel`
(`live`/`page` engines, `rememberViewport`), `TerminalHistoryForwardLoader`, `screenId.ts`'s
`sessionStorage` pattern.

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) this change runs into.

### ⚠ DURING — Terminal native scrolling model — [`2026-07-28-terminal-native-scrolling-model.md`](../todo/2026-07-28-terminal-native-scrolling-model.md)

This node fixes its "Persisted scroll position across reconnects" item. The entry is NOT marked
✅ RESOLVED HERE and its file is NOT deleted at wrap: the daemon-side PageList item stays open by
operator decision (2026-12-13), and n2 takes the paged-fill item. At wrap, narrow the entry to the
PageList remainder.

### ⚠ DURING — Terminal lazy scroll-up — LiveKit transport & unified surface — [`2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md`](../todo/2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md)

Same persisted-scroll item recorded there. Same treatment: narrowed at wrap, file stays for the
unified-surface remainder.

### ⚠ DURING — `tddy-terminal-web` does not typecheck — [`2026-11-07-terminal-web-does-not-typecheck.md`](../todo/2026-11-07-terminal-web-does-not-typecheck.md)

14 pre-existing errors, all in test code; production `src/` is clean and `Web lint` excludes the
package. New code in this node must typecheck; the excluded gate is not this node's to fix.

`packages/tddy-terminal-web` has no `docs/code-issues/` (not analyzed) — named here per Step 2b;
no claimed issue is in this node's path.

## Draft PR contract

First push of this PR (commit 2): `PersistedTerminalViewport` +
`loadPersistedViewport`/`savePersistedViewport` in `lib/terminalViewportPersistence.ts`, the
page-viewport members on `TerminalModel` (`rememberPageViewport`/`pageViewport`), and the failing
tests below. `/green` implements the restore behaviour in the same PR; it never merges at this
state.

## Green wave

**Wave:** 1 of 1
**Greenable independently:** yes — every test mounts this node's own component or injects a
history-fetcher double
**Concurrent with:** n2 (#term-scroll 2/2, standalone)
**Blocks:** nothing

Real dependency edges: none. n1 and n2 are independent standalone PRs.

## Affected Packages

- **tddy-terminal-web**: [README.md](../../packages/tddy-terminal-web/README.md) — viewport
  persistence + restore
  - [terminal-session.md](../../packages/tddy-terminal-web/docs/terminal-session.md) — model-store
    viewport memory extended at wrap

## Related Feature Documentation

- [PRD-2026-12-13-terminal-scroll-restore.md](../../docs/ft/web/1-WIP/PRD-2026-12-13-terminal-scroll-restore.md)
- [terminal-replay-lazy-scroll.md](../../docs/ft/web/terminal-replay-lazy-scroll.md)

## Summary

Persist the terminal viewport (pane + distance from the newest end) in `sessionStorage` and
restore it on re-open/reload, landing scrolled-up readers in the filled history page at their
remembered position.

## Background

See PRD. State A: the model remembers the live viewport only across view-slot eviction in one
page lifetime (`terminalModelStore.ts` `RememberedViewport`); a `SNAPSHOT` re-open repaints the
live engine at the tip and a reload loses the store.

## Scope

- [ ] **Implementation**: viewport persistence lib, page-viewport memory, restore on ready/re-open
- [ ] **Testing**: acceptance + unit tests below, all passing
- [ ] **Package Documentation**: updated at wrap (`terminal-session.md`, feature doc)

## Technical Changes

### State A (Current)

- `TerminalModel.viewport: RememberedViewport` (`number | "bottom"`, top-based live line),
  remembered on view loss, restored on the next view. In-memory only.
- Every stream open is `SNAPSHOT`; the snapshot (RIS repaint) lands the live viewport at the tip.
- The page pane lands `scrollToBottom()` after every fill; its viewport is never remembered.
- No `sessionStorage` use except `screenId.ts`.

### State B (Target)

- `PersistedTerminalViewport { pane: "live" | "page", linesFromEnd: number }` persisted per
  `sessionId/terminalId` in `sessionStorage`; `linesFromEnd = 0` means following the tip.
- The model also remembers the page viewport (distance-from-end), symmetric with the live one.
- On view ready after a (re)open: `linesFromEnd = 0` → live at bottom (today's behaviour);
  otherwise run the forward fill and land in the page pane `linesFromEnd` above its bottom.
  Failed/empty fill → stay live, affordance remains.
- Scrolling, pane swaps, typing-to-bottom, and "Back to live" keep the persisted value current.

### Delta

#### tddy-terminal-web

- **New**: `src/lib/terminalViewportPersistence.ts` (+ unit tests).
- **Model**: page-viewport memory on `TerminalModel` in `src/model/terminalModelStore.ts`.
- **Session**: persist on scroll/pane change; restore trigger in
  `src/session/useHistoryDoubleBuffer.ts` and `src/TerminalSession.tsx`.

## Implementation Milestones

- [ ] Contract surface + failing tests (pass 2, commit 2)
- [x] USER REVIEW — acceptance tests (6e, operator's)
- [ ] Green: persistence round-trip, restore-after-fill landing, no-blank-page guard
- [ ] Scoped verification: single new Cypress spec + `bun test src` for the package

## Testing Plan

**Primary level**: Cypress component (the behaviour is viewport + pane state across a remount),
with `bun test` unit tests for the persistence lib (the `screenId.test.ts` in-memory
`sessionStorage` pattern). Fluent-tests style: Given/When/Then, named drivers, no raw selectors.

### Acceptance Tests

#### tddy-terminal-web

- [ ] **Component**: a viewer scrolled up on live is restored to the same lines after the stream
      re-opens (`cypress/component/TerminalScrollRestore.cy.tsx`)
- [ ] **Component**: a viewer reading history is restored to the same position after a reload
      (remount with persisted state) (`cypress/component/TerminalScrollRestore.cy.tsx`)
- [ ] **Component**: a viewer at the live tip reconnects to the live tip and no history fetch is
      issued (`cypress/component/TerminalScrollRestore.cy.tsx`)
- [ ] **Component**: a failed restore fill leaves the viewer on live with the affordance, never a
      blank page (`cypress/component/TerminalScrollRestore.cy.tsx`)
- [ ] **Unit**: persisted viewport round-trips per terminal key and defaults to following the tip
      (`src/lib/terminalViewportPersistence.test.ts`)

## Decisions & Trade-offs

- **Distance-from-end, not absolute line**: the snapshot repaint and ring eviction move absolute
  line numbers; distance from the newest end is the only anchor that means the same thing after a
  re-open. Cost: new output arriving during the outage shifts the restored lines by that output —
  accepted, it is what "where I was relative to the end" means.
- **Scrolled-up live restores into the history page**: after a snapshot the live scrollback is
  gone; the page is the surface that holds those lines. The grey history scheme makes the switch
  visible rather than silent.
- **`sessionStorage`, not the daemon**: per-tab, survives reload, no wire change. Cross-device
  restore was offered and declined by the operator (2026-12-13).

## TODO

- [x] Record initial discovery (`2026-12-13-term-scroll-restore-viewport-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
