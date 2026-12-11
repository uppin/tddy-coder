# 2026-12-12 — Terminal scroll-mode stories on the live terminal simulator

**Type:** Feature

`components/Terminal Scroll Modes` (`src/tddy-terminal-web/TerminalScrollModes.stories.tsx`):
**ScrollMode** — a program printing numbered normal-screen lines that keep scrolling, with the
wheel scrolling the live terminal's own 10,000-line scrollback and "Jump to live ↓" returning to
the bottom; **FullScreenMode** — a program on the alternate screen with SGR mouse tracking that
repaints a frame per tick and shows the wheel reports it receives. Both run on
`tddy-terminal-web`'s `LiveTerminalSimulator` (imported as `tddy-terminal-web/live-terminal-sim`)
on its timer driver, and mount `TerminalSession` inside `UploadProgressProvider` — the provider
the session terminal's file-drop affordance requires.

Covered by `tddy-web`'s scoped Storybook e2e spec
`cypress/e2e/terminal-scroll-modes-stories.cy.ts` (2/2 on the wrapped tree).

Stack: `#term-buffer` 1/3 (PR [#1216](https://github.com/uppin/tddy-coder/pull/1216)).
