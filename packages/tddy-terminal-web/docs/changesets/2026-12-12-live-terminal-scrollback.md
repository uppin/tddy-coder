# 2026-12-12 — The live terminal keeps a bounded scrollback you can wheel through

**Type:** Feature

The live pane's `TerminalView` is constructed with `LIVE_SCROLLBACK` — 10,000 normal-screen
scrollback lines — so the wheel scrolls live output natively while it keeps streaming in. The
alternate screen never adds to it: xterm.js never pushes alternate-screen content into scrollback,
and the agent (with tmux, vim and every other pane-duplicating TUI) runs on the alternate screen,
which retires the old `scrollback: 0` duplicate-pane mitigation. Inline normal-screen TUIs may
leave duplicate frames in the scrollback; accepted.

- `useLiveViewportFollow` (`src/session/useLiveViewportFollow.ts`) reports whether the live viewport
  is scrolled up, re-reading on every scroll and after every parsed write (the terminal handle
  gained `onScroll(listener)` beside `onWriteParsed`); `JumpToLivePill`
  (`src/session/JumpToLivePill.tsx`, `data-testid="jump-to-live"`) offers the way back to the
  bottom while it holds; typing returns to the bottom through xterm's own scroll-on-keystroke.
- The hidden test probes (`terminal-buffer-text`, `terminal-older-buffer-text`) serialize only a
  **bounded tail** of each buffer — the last 1,000 lines (`BUFFER_TEXT_TAIL_LINES` in
  `useTerminalMirrors`, read through the engine's new `readLastLines(count)` and the handle's
  `getBufferText(maxLines)`), memoized by content revision, on every mount. This supersedes both
  the planned `showBufferTextForTest` gate and
  [the 2026-10-25 memo-only decision](../../../tddy-web/docs/changesets/2026-10-25-terminal-buffer-text-poll-cpu.md):
  the memo alone re-serializes the whole buffer on every revision bump — with a 10,000-line
  scrollback, a Cypress probe run with whole-buffer serialization took 23 minutes for one test,
  and with the tail it runs in seconds — while a flag gate would have emptied the probes of every
  mount that does not set it (five `tddy-session-web` component specs read them through
  `GrpcSessionTerminal`/`SessionMainPane`). The bounded tail keeps the per-revision cost fixed with
  no test-only branch.
- The live terminal simulator (`scripts/live-terminal-sim/liveTerminalSimulator.ts`, exported as
  `tddy-terminal-web/live-terminal-sim`) is a dev/test tool beside `scripts/wheel-tui/`: an
  in-memory `TerminalFeed` whose program advances one step per `tick()` — numbered normal-screen
  lines in `scroll` mode, an alternate-screen frame that repaints per tick and counts the SGR wheel
  reports it receives in `fullscreen` mode — with a timer driver (`start`/`stop`) for stories.

Tests (all passing on the wrapped tree): `bun test src` 202/202 (the simulator's four new unit
tests included); Cypress component `TerminalLiveScrollback` 9/9 — including the 10,000-line
scrollback cap test with `showBufferTextForTest` off — `TerminalSession` 9/9,
`TerminalHistoryPaging` 27/27, `TerminalEngineContract` 21/21 (new `readLastLines` contract test);
the five `tddy-session-web` component specs that read the buffer-text probes scoped and green
(17 tests); `tddy-web`'s scoped Storybook e2e `terminal-scroll-modes-stories.cy.ts` 2/2.

Stack: `#term-buffer` 1/3 (PR [#1216](https://github.com/uppin/tddy-coder/pull/1216)); the
`view-cap` node builds on it. Deferred: `TerminalSession.tsx` reached the 500-production-line
budget (484 → 500) — `docs/dev/todo/2026-12-12-terminalsession-ts-reached-500-lines.md`.
