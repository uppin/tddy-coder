import { describe, expect, test } from "bun:test";
import { xtermTerminalOptions } from "./xtermTerminalOptions";

const anEngine = { cols: 80, rows: 24, fontSize: 14 };

describe("xtermTerminalOptions", () => {
  test("forces the browser's own selection on an Option-drag on macOS", () => {
    // When
    const options = xtermTerminalOptions(anEngine);

    // Then
    expect(options.macOptionClickForcesSelection).toBe(true);
  });

  test("keeps the grid, font size and scrollback it was given", () => {
    // When
    const options = xtermTerminalOptions({ ...anEngine, scrollback: 500 });

    // Then
    expect({ cols: options.cols, rows: options.rows, fontSize: options.fontSize, scrollback: options.scrollback }).toEqual({
      cols: 80,
      rows: 24,
      fontSize: 14,
      scrollback: 500,
    });
  });

  test("leaves out an option it was not given, so xterm keeps its default", () => {
    // When
    const options = xtermTerminalOptions(anEngine);

    // Then — an undefined `scrollback` would throw while xterm allocates the buffer
    expect(Object.keys(options)).not.toContain("scrollback");
  });
});
