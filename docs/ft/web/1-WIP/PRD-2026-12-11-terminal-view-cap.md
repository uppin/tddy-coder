# Terminals keep their state in memory; only the four most recent are rendered - PRD

**Date**: 2026-12-11
**PRD Type**: Enhancement
**Streak**: `#term-buffer` — n3 `view-cap` (branch `feature/term-buffer/view-cap`, stacked on n1)

## Affected Features

- **Primary Feature**: [Session terminal tabs](../session-terminal-tabs.md) — every attached session's terminals keep streaming, but at most four have a rendered view; the rest are restored on demand.
- **Related Feature**: [Session drawer — fast session change](../session-drawer.md) — switching back to a session whose view was evicted restores it instantly.
- **Related Feature**: [Terminal Replay — Lazy Scroll-up History](../terminal-replay-lazy-scroll.md) — *Live terminal always mounted & streaming* becomes *always streaming; rendered while among the four most recent*.
- **Related Feature**: [Terminal package](../terminal-package.md) — the terminal's state is held apart from its view.

## Summary

A terminal's state — its screen, its scrollback, its scroll position and its modes — lives in memory,
apart from the component that renders it. At most **four** terminals, across every attached session
and tab, have a rendered view (DOM plus a WebGL context); when a fifth is shown, the **least recently
shown** loses its view. A terminal without a view keeps receiving its output stream, so when it is
shown again its view is restored at once — the current screen, the full scrollback and the scroll
position it was left at — without reopening the stream.

## Background

Today every attached session's Agent pane and every terminal tab stay mounted and streaming, hidden
with `display:none`. Each pane holds two xterm.js terminals (live and the history page), and each
takes a WebGL context; browsers allow about 16, so roughly eight panes reach context loss, after which
the DOM renderer takes over. The operator asked for buffering to happen in memory, separated from
rendering, with a cap on always-on terminals: the others are destroyed as components, their
in-memory state kept (2026-12-11 interview). Choices made: **LRU**, cap **4**, evicted terminals
**keep streaming**, the state held in a **detachable xterm.js terminal** (no new dependency).

## Proposed Changes

### What's Changing

- A terminal's model (bytes parsed into screen + scrollback, modes, scroll position) lives in a store
  keyed by session and terminal, outside the component tree, and owns the terminal's output stream.
- A rendered view attaches the model to the page; at most **4** views exist at once, chosen by
  least-recently-shown. The visible terminal always has a view.
- An evicted terminal's view is destroyed (no DOM, no WebGL context); its model keeps parsing output.
- Showing it again restores the view instantly with the current screen, the scrollback and the scroll
  position it was left at; no snapshot is requested and the stream is not reopened.
- Closing a tab, detaching a session or a session ending releases its terminals' models and streams,
  as today.
- Storybook: a story with more simulated terminals than the cap, where an evicted terminal is
  restored with its scrollback and scroll position.

### What's Staying the Same

- Streaming: every attached terminal receives its output, shown or not.
- Control lease, input, input acknowledgement and refusals, snapshot open and resync on gap.
- The grey history page and the live scrollback (n1) — held per terminal like the rest of its state.

## Impact Analysis

### Technical Impact

`tddy-terminal-web` (store, detachable engine, `TerminalSession` as a view), `tddy-session-web`
(`SessionRuntime` / `SessionMainPane` / `GrpcSessionTerminal` hand terminals to the store and render
only the views the cap allows), `tddy-storybook` + one `tddy-web` Storybook e2e spec. No server
change. WebGL contexts in use drop to at most 8 (4 views × live + page).

### User Impact

Many attached sessions and tabs no longer degrade rendering; switching to a recent terminal is
instant as before, and switching to an older one is instant too, with nothing lost.

## Implementation Plan

One PR (`#term-buffer 3/3`), stacked on n1 (its restore test exercises n1's bounded scrollback and its
story uses n1's simulator).

## Acceptance Criteria

- [ ] With five terminals shown one after another, only the four most recently shown have a rendered view (and a WebGL context or DOM renderer).
- [ ] The least recently shown terminal loses its view first; showing a terminal again makes it most recent.
- [ ] Output written to a terminal while it has no view is on its screen when it is shown again.
- [ ] A restored terminal shows its scrollback and the scroll position it was left at.
- [ ] Restoring a view opens no new stream and requests no snapshot.
- [ ] Closing a tab or detaching a session closes its stream and drops its model.
- [ ] Storybook story over the cap: an evicted simulated terminal is restored with its scrollback.

## References

### Affected Features (Complete List)

- [docs/ft/web/session-terminal-tabs.md](../session-terminal-tabs.md)
- [docs/ft/web/session-drawer.md](../session-drawer.md)
- [docs/ft/web/terminal-replay-lazy-scroll.md](../terminal-replay-lazy-scroll.md)
- [docs/ft/web/terminal-package.md](../terminal-package.md)

### Related Documentation

- [packages/tddy-terminal-web/docs/terminal-session.md](../../../../packages/tddy-terminal-web/docs/terminal-session.md)
- [packages/tddy-terminal-web/docs/xterm-engine.md](../../../../packages/tddy-terminal-web/docs/xterm-engine.md)
