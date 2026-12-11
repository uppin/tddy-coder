# 2026-12-12 — The live terminal keeps a bounded scrollback you can wheel through

**Type:** Feature
**Packages:** tddy-terminal-web, tddy-storybook, tddy-web

The live terminal pane keeps `LIVE_SCROLLBACK` — 10,000 lines of normal-screen scrollback — so the
wheel scrolls it natively while output streams in. A scrolled-up viewport stays put, with a
"Jump to live ↓" pill (`data-testid="jump-to-live"`) back to the bottom; typing returns to the
bottom too. The alternate screen keeps no scrollback, so a full-screen mouse-tracking program owns
the wheel; the greyed history page stays for output older than the live buffer. Storybook gains the
live terminal simulator (`tddy-terminal-web/live-terminal-sim`, a dev/test tool beside
`scripts/wheel-tui/`) and the `components/Terminal Scroll Modes` stories; `tddy-web` gains the
scoped Storybook e2e spec `cypress/e2e/terminal-scroll-modes-stories.cy.ts`.

The hidden test probes serialize only a bounded tail of each buffer (the last 1,000 lines, memoized
by content revision) — superseding both the planned `showBufferTextForTest` gate and
[2026-10-25-terminal-buffer-text-poll-cpu.md](../../../packages/tddy-web/docs/changesets/2026-10-25-terminal-buffer-text-poll-cpu.md)'s
memo-only decision: with a 10,000-line scrollback, whole-buffer serialization per revision bump
took a probe run 23 minutes for one test, while the bounded tail keeps the cost fixed with no
test-only branch and keeps the probes of every mount populated (five `tddy-session-web` component
specs read them through `GrpcSessionTerminal`/`SessionMainPane`).

Backlog: `docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md`'s premise ("the live
terminal has no scrollback") was corrected in its opening paragraph — its persisted-scroll-position
and PageList-emulator items stay open; `docs/dev/todo/2026-12-12-terminalsession-ts-reached-500-lines.md`
records the deferred decomposition of `TerminalSession.tsx` (484 → 500 production lines, shared
with the stack's `view-cap` node).

Per-package entries: [tddy-terminal-web](../../../packages/tddy-terminal-web/docs/changesets/2026-12-12-live-terminal-scrollback.md),
[tddy-storybook](../../../packages/tddy-storybook/docs/changesets/2026-12-12-terminal-scroll-mode-stories.md).

Stack: `#term-buffer` 1/3 (PR [#1216](https://github.com/uppin/tddy-coder/pull/1216)); the
`view-cap` node builds on it.
