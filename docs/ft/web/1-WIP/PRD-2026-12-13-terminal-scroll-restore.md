# PRD: Restore the terminal viewport across reconnects and reloads

**Date**: 2026-12-13
**Type**: Feature (amendment to Terminal Replay — Lazy Scroll-up History)
**Streak**: `#term-scroll` — n1 of 2 (standalone)
**Affected features**: [Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md)

## Summary

A viewer who scrolled up to read earlier output loses their place on every reconnect and every
page reload: the stream re-opens with a `SNAPSHOT`, the live terminal repaints at the live tip,
and the page (history) view always lands at its bottom. This PRD restores the viewport the viewer
left: which pane they were on, and how far from the live end they were reading.

## Background

The in-memory model store (#1219) already remembers the live viewport across view-slot eviction
within one page lifetime. It does not survive a stream re-open (the snapshot repaint resets the
live buffer) or a reload (the store is gone). The backlog entry
`docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md` records this as the
native-scrolling model's open "Persisted scroll position across reconnects" item. Operator
decision 2026-12-13: restore across reload + reconnect (not daemon-persisted, not per-device).

## Proposed changes

- The terminal remembers, per `sessionId/terminalId`: the foreground pane (`live` | `page`), and
  the reading position as a distance in lines from the newest end of that pane's scrollback
  (`0` = following the live tip). Persisted in `sessionStorage` (per-tab, survives reload, dies
  with the tab — the `screenId.ts` precedent in the same package).
- On a fresh mount or a re-opened stream: following-the-tip restores as today (live, at bottom).
  A scrolled-up live position, or a page position, restores by filling history (the existing
  forward fill) and landing in the history page at the remembered distance from its newest end.
  Rationale: after a snapshot repaint the pre-reconnect live scrollback no longer exists in the
  live engine; the history page is the only surface that holds those lines, and it is already the
  surface for reading older output.
- A failed or empty restore fill never swaps to a blank page: the viewer stays on live at the
  bottom and the "Load earlier output" affordance remains (existing no-blank-page rule).
- Typing, "Jump to live ↓", and "Back to live" clear the remembered scrolled-up position exactly
  as they return the viewer to the tip today.

## What's staying the same

- Snapshot-on-every-open, the double-buffer panes, the grey history scheme, the manual history
  toggle, mouse-tracking gating, and the 4-view cap. No wire change. No daemon change.

## Acceptance criteria

- [ ] Scrolled up on live → transport reconnect → viewer lands back at the same lines (history
      page at the remembered distance from its end), live output still current underneath.
- [ ] Viewing history at a scrolled position → page reload → same position restored.
- [ ] At the live tip → reconnect/reload → lands at the live tip (no history fill issued).
- [ ] Restore fill fails or returns nothing → stays on live, no blank page, affordance remains.
- [ ] "Back to live" / typing after a restore returns to the tip and is what the next reconnect
      restores.

## References

- [Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md) § Future scope
- `packages/tddy-terminal-web/docs/terminal-session.md` § The terminal model store and the view cap
