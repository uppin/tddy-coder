/**
 * The options the xterm engine constructs its `Terminal` with, from the engine's own options.
 *
 * Besides the grid, font, theme and scrollback, it forces the browser's own text selection on an
 * Option-drag on macOS (`macOptionClickForcesSelection`), as Shift-drag does everywhere: inside a
 * program that tracks the mouse — tmux with `mouse on`, Claude — a plain drag belongs to the program,
 * and the modifier is how the operator selects in the browser instead (`#term-buffer` 2/3).
 *
 * Docs: packages/tddy-terminal-web/docs/xterm-engine.md
 */

import type { ITerminalInitOnlyOptions, ITerminalOptions } from "@xterm/xterm";
import type { TerminalEngineOptions } from "./TerminalEngine";

export function xtermTerminalOptions(
  options: TerminalEngineOptions,
): ITerminalOptions & ITerminalInitOnlyOptions {
  const { cols, rows, fontSize, fontFamily, theme, scrollback } = options;
  return {
    cols,
    rows,
    fontSize,
    // An option left out keeps xterm's default; passed as `undefined` it overrides it (an
    // undefined `scrollback` throws while the buffer is allocated).
    ...(fontFamily !== undefined && { fontFamily }),
    ...(theme !== undefined && { theme }),
    ...(scrollback !== undefined && { scrollback }),
    // The Unicode 11 width provider is a proposed API.
    allowProposedApi: true,
    macOptionClickForcesSelection: true,
  };
}
