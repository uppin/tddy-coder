# 2026-12-12 — The xterm `Terminal` options come from `xtermTerminalOptions`, with Option-drag selection on macOS

**Type:** Feature

`src/engine/xtermTerminalOptions.ts` builds the xterm.js `Terminal` options the engine constructs
its terminal with — the grid, font, theme and scrollback it was given (an option left out keeps
xterm's default), `allowProposedApi`, and now `macOptionClickForcesSelection: true`: inside a
program that tracks the mouse (tmux with `mouse on`, Claude's fullscreen renderer) a plain drag
belongs to the program, and on macOS **Option-drag** — like **Shift-drag** everywhere — forces the
browser's own selection. `xtermEngine.open` constructs the `Terminal` from it;
`engineBoundary.test.ts` counts the file among the engine's.
