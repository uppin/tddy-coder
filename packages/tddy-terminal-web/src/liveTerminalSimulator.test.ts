import { describe, expect, test } from "bun:test";
import type { TerminalFrame } from "tddy-client-web/connections/terminal";
import { LiveTerminalSimulator } from "../scripts/live-terminal-sim/liveTerminalSimulator";

/** Everything the simulator wrote to its feed, decoded, in order. */
function outputOf(simulator: LiveTerminalSimulator): () => string {
  const frames: TerminalFrame[] = [];
  simulator.feed.stream.onMessage((frame) => frames.push(frame));
  return () => frames.map((frame) => new TextDecoder().decode(frame.data)).join("");
}

const SGR_WHEEL_UP = "\x1b[<64;10;5M";
const SGR_WHEEL_DOWN = "\x1b[<65;10;5M";

describe("LiveTerminalSimulator", () => {
  test("writes one numbered line per tick in scroll mode", () => {
    // Given
    const simulator = new LiveTerminalSimulator({ mode: "scroll" });
    const output = outputOf(simulator);

    // When
    simulator.tick(3);

    // Then
    expect(output()).toBe("line 00001\r\nline 00002\r\nline 00003");
    expect(simulator.ticks).toBe(3);
  });

  test("enters the alternate screen with SGR mouse tracking on the first tick in fullscreen mode", () => {
    // Given
    const simulator = new LiveTerminalSimulator({ mode: "fullscreen" });
    const output = outputOf(simulator);

    // When
    simulator.tick();

    // Then
    expect(output().startsWith("\x1b[?1049h\x1b[?1002h\x1b[?1006h")).toBe(true);
    expect(output()).toContain("frame 1");
  });

  test("counts SGR wheel reports sent to it and shows the count on its next frame", () => {
    // Given
    const simulator = new LiveTerminalSimulator({ mode: "fullscreen" });
    const output = outputOf(simulator);
    simulator.tick();

    // When
    simulator.feed.stream.send(new TextEncoder().encode(SGR_WHEEL_UP + SGR_WHEEL_UP + SGR_WHEEL_DOWN));
    simulator.tick();

    // Then
    expect(simulator.wheelReports).toEqual({ up: 2, down: 1 });
    expect(output()).toContain("wheel up: 2 down: 1");
  });

  test("does not pass the terminal's grid report to the program as input", () => {
    // Given
    const simulator = new LiveTerminalSimulator({ mode: "scroll" });

    // When — the terminal reports its grid, then the operator types
    simulator.feed.stream.send(new TextEncoder().encode("\x1b]resize;85;23\x07ls"));

    // Then
    expect(simulator.inputReceived).toBe("ls");
  });
});
