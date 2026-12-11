# The live terminal keeps a bounded scrollback you can wheel through - PRD

**Date**: 2026-12-11
**PRD Type**: Requirement Update
**Streak**: `#term-buffer` — n1 `live-scrollback` (branch `feature/term-buffer/live-scrollback`)

## Affected Features

- **Primary Feature**: [Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md) — reverses the decision *Live `scrollback: 0` over native per-screen scrollback*; the live terminal keeps a bounded native scrollback, the grey history page stays for output older than it.
- **Related Feature**: [Web Terminal](../web-terminal.md) — *Connected Terminal UX*: wheel on the normal screen scrolls the terminal natively; a "Jump to live" pill while scrolled up.
- **Related Feature**: [Terminal package](../terminal-package.md) — Storybook coverage of the terminal's two scroll modes with a live simulated feed.

## Summary

The live terminal pane keeps the last **10,000 lines** of normal-screen output as native scrollback. On
the normal screen the mouse wheel (and a touch drag) scrolls through it the way a desktop terminal
does. While the operator is scrolled up and output keeps arriving, the view stays where they put it
and a **"Jump to live ↓"** pill appears until they return to the bottom; typing returns to the bottom.
A full-screen program (alternate screen) is unchanged: it adds no scrollback, and the wheel goes to
the program. Storybook gains a live terminal simulator and stories for both modes.

## Background

The live pane is pinned at `scrollback: 0` (lazy-scroll PRD, *Decisions*): that was the mitigation for
duplicate panes left behind by TUI repaints when the emulator was ghostty-web. The cost is that a plain
shell or an inline program cannot be scrolled from the browser at all — every scroll-up goes through
the grey *Load earlier output* page, a separate terminal filled from the daemon's capture. The operator
asked whether the terminal can keep a limited buffer to scroll up through, and chose a bounded live
scrollback of 10,000 lines (2026-12-11 interview).

Duplicate panes come from repaints on the **alternate** screen being pushed into scrollback; xterm.js
never moves alternate-screen content into scrollback, and Claude (the main agent) runs on the
alternate screen (`CLAUDE_CODE_NO_FLICKER=1`). An inline TUI that repaints on the **normal** screen can
still leave repeated frames in the scrollback — accepted, and stated in the feature doc.

## Proposed Changes

### What's Changing

- Live pane scrollback: `0` → **10,000 lines** (normal screen only).
- Wheel / touch drag on the normal screen scrolls the live terminal's own scrollback (xterm.js's
  native viewport route — already what the emulator does once there is scrollback).
- **Scrolled-up behaviour:** new output never moves a scrolled-up viewport; a **"Jump to live ↓"** pill
  is shown while the viewport is above the bottom; clicking it, or typing, returns to the bottom and
  hides it.
- **Storybook:** a *live terminal simulator* fixture (an in-memory terminal feed that keeps writing on a
  timer), and stories **Scroll mode** (normal-screen output that keeps scrolling) and **Full-screen
  mode** (an alternate-screen, mouse-tracking program that keeps repainting and reports the wheel it
  receives), each with a Storybook e2e spec.

### What's Staying the Same

- The grey history page (*Load earlier output* / *View history* / *Back to live*) and its forward
  fill — for output older than the live buffer.
- Full-screen programs: no scrollback, wheel routed to a mouse-tracking program, arrows on an
  alternate screen without tracking (the emulator's own routing).
- The feed, the snapshot open, the daemon's capture ring and history RPC.
- Touch-scroll routing (its *viewport* route now has something to scroll on the live pane).

## Impact Analysis

### Technical Impact

`tddy-terminal-web` (live `TerminalView` scrollback, the jump-to-live pill, its scroll-state
reading), `tddy-storybook` (simulator fixture, stories), `tddy-web` (Storybook e2e spec only). No
server change. Memory: up to 10,000 lines × cols per live terminal (~1–3 MB at typical widths).

### User Impact

A shell, a build log or an inline program can be scrolled with the wheel immediately, without the
history toggle; the operator can read back while output streams and is never yanked to the bottom.

## Implementation Plan

One PR (`#term-buffer 1/3`): the live scrollback and pill in `tddy-terminal-web` with Cypress
component tests, the simulator and stories in `tddy-storybook`, and the Storybook e2e spec.

## Acceptance Criteria

- [ ] On the normal screen, output beyond the visible rows is kept as scrollback, up to 10,000 lines (older lines are dropped).
- [ ] A wheel-up on the normal screen scrolls the live terminal into its scrollback (no history page swap, no input sent to the program).
- [ ] While scrolled up, new output does not move the viewport, and "Jump to live ↓" is shown.
- [ ] Clicking "Jump to live ↓" returns to the bottom and hides the pill; typing does the same.
- [ ] On the alternate screen no scrollback accumulates, and a wheel over a mouse-tracking program is reported to the program, not scrolled.
- [ ] "Load earlier output" is still offered on the normal screen and still fills the grey page.
- [ ] Storybook *Scroll mode* story: simulated output keeps arriving; the wheel scrolls back and the pill appears.
- [ ] Storybook *Full-screen mode* story: a simulated alternate-screen program keeps repainting; the wheel reaches the program (it shows the reports it received) and the terminal keeps no scrollback.

## References

### Affected Features (Complete List)

- [docs/ft/web/terminal-replay-lazy-scroll.md](../terminal-replay-lazy-scroll.md)
- [docs/ft/web/web-terminal.md](../web-terminal.md)
- [docs/ft/web/terminal-package.md](../terminal-package.md)

### Related Documentation

- [packages/tddy-terminal-web/docs/terminal-session.md](../../../../packages/tddy-terminal-web/docs/terminal-session.md)
- [docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md](../../../dev/todo/2026-07-28-terminal-native-scrolling-model.md)
