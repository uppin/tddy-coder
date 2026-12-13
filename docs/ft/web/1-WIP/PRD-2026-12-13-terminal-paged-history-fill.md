# PRD: Page the history forward-fill to the scrollback budget

**Date**: 2026-12-13
**Type**: Feature (amendment to Terminal Replay — Lazy Scroll-up History)
**Streak**: `#term-scroll` — n2 of 2 (standalone)
**Affected features**: [Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md)

## Summary

Loading earlier output transfers the entire retained capture from offset `0` to the live tip,
even though the history page terminal retains only its last 50,000 lines (`PAGE_SCROLLBACK`).
On a long session most transferred bytes are parsed and immediately discarded. The fill should
fetch only the window the page scrollback keeps.

## Background

The backlog entry `docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md` records this as
the "Paged forward-fill" item. The capture ring is byte-addressed and has no line-window API;
the client cannot derive bytes-per-line. Operator decision 2026-12-13: the daemon answers the
window — the capture reports the byte offset where the last N lines begin, and
`GetTerminalHistory` honours a fill that starts there.

## Proposed changes

- `TerminalCapture` gains a line-window scan: the absolute byte offset at which the last
  `max_lines` lines of retained output begin (escape-boundary safe, like ring eviction).
- `GetTerminalHistory` gains an optional window request: when set, the effective
  `from_offset` is clamped up to that window start; chunks report the clamped `start_offset`
  and `at_oldest` as today. Unset = today's behaviour, byte for byte.
- The web fill requests the window for `PAGE_SCROLLBACK` lines, so the first chunk starts at the
  window start instead of `0`. The page lands at its bottom exactly as today; everything the
  viewer could scroll to is identical, only the discarded prefix is never transferred.

## What's staying the same

- Forward, append-only fill; no prepend; the double-buffer panes; `atEnd` termination;
  unanchored (room-carried) fills end on `atEnd` as today. Recorded (stopped-terminal) history
  pages through the same clamp.

## Acceptance criteria

- [ ] A capture longer than the window: the first history chunk starts at the window-start
      offset, and total transferred bytes cover only the retained window.
- [ ] A capture shorter than the window: the fill is byte-identical to today (starts at the
      ring's oldest byte, `at_oldest` on the first chunk).
- [ ] The filled page's scrollable content ends at the same newest line as today's fill, and its
      oldest scrollable line is the window's first line.
- [ ] No window requested: daemon answers exactly as today (parity suite stays green).

## References

- [Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md) § Out of scope
- `packages/tddy-terminal-rpc/docs/terminal-session-service.md` § The replay contract
- `packages/tddy-task/docs/terminal-capture.md`
