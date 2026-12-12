# 2026-12-12 — The terminal model store and the view cap

**Type:** Architecture Change

A terminal's state — the parsed screen, the scrollback, the modes, the scroll position and the
history page — moved into `src/model/terminalModelStore.ts`, outside the component tree: one
`TerminalModel` per `terminalModelKey(sessionId, terminalId)`, owning the feed subscription
(output-offset accounting, lazy-history anchor), the live and page engines (created eagerly,
parsing with or without a view), the history page's filled state, the remembered viewport and the
feed's end. A re-opened stream rewires the model onto the new feed instead of discarding it;
`release` closes the stream and disposes the engines.

`src/model/terminalViewSlots.ts` grants at most `TERMINAL_VIEW_CAP = 4` views across every attached
session and tab, least-recently-shown giving way; the shown terminal never evicts itself, and
`forget` frees a released terminal's slot for nobody.

`TerminalEngine` gained `attach`/`detach`/`attached`: the xterm.js `Terminal` is created with the
engine and parses writes whether or not it is on a page; `detach` releases the WebGL renderer and
removes the element while the terminal keeps its state, and `attach` re-parents the same element
into any container and reloads WebGL. `TerminalView` takes an `engine` prop to show a caller-owned
engine (attaching it into its container, detaching rather than disposing on unmount).

`TerminalSession` is now a view over that model: it takes `modelKey` and `shown`, renders its panes
only while it holds a slot, lands the viewport where the last view left it, and holds a private
model (with its stream's lifetime) when mounted bare. The live/page pane pair with their
affordances moved to `src/session/TerminalSessionPanes.tsx` behaviour-unchanged — the pane pair was
the named seam of the over-budget `TerminalSession.tsx` (529 → 405 production lines), whose
deferral entry this change resolves. The per-frame view concerns (byte metering, the offset
surfaced through `onOffsetUpdate`, the debug and test probes' captures, the live mode watching) ride
on the model's frame stream (`model.onFrame`).

`TerminalSession` still closes its stream when a bare mount unmounts; an owner (`modelKey`) closes
it through `release`. Acceptance: `terminalViewSlots.test.ts` (7, bun), the engine contract suite
24/24 including its detach/attach half, `TerminalViewCap.cy.tsx` 5/5 on the live terminal
simulator, and the pre-existing `TerminalSession` / `TerminalLiveScrollback` suites unchanged.
