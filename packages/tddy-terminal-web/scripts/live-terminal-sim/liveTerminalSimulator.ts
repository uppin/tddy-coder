/**
 * A live terminal that keeps producing output: an in-memory {@link TerminalFeed} whose program
 * advances one step per {@link LiveTerminalSimulator.tick}.
 *
 * Dev/test tool, not product code (like `scripts/wheel-tui/`). Storybook runs it on a timer
 * (`start` / `stop`) so a story keeps scrolling or repainting; tests drive `tick()` themselves, so
 * nothing in a test waits on a clock.
 *
 * Two programs:
 *
 * - **`scroll`** — normal screen: each tick writes one numbered line (`line 00001`, `line 00002`,
 *   …; a line break precedes every line but the first, so the cursor rests at the end of the newest
 *   line), and the output scrolls off the top into the terminal's scrollback.
 * - **`fullscreen`** — a full-screen program: the first tick enters the alternate screen (DEC 1049)
 *   with button-event mouse tracking and SGR encoding (1002 + 1006); every tick repaints one frame
 *   (`frame N`) showing the wheel reports the program has received, which it parses from the input
 *   written to the feed.
 *
 * Docs: packages/tddy-terminal-web/docs/terminal-session.md
 */

import type {
  TerminalFeed,
  TerminalHistoryFetcher,
} from "tddy-client-web/connections/terminal";

/** Which program the simulator runs. */
export type LiveTerminalMode = "scroll" | "fullscreen";

export interface LiveTerminalSimulatorOptions {
  readonly mode: LiveTerminalMode;
  /** Grid the program draws for (its frame width); defaults 80 × 24. */
  readonly cols?: number;
  readonly rows?: number;
  /** Served as the feed's `history`, so the terminal offers its older-history page; omitted → none. */
  readonly history?: TerminalHistoryFetcher;
}

/** Wheel reports (SGR buttons 64 / 65) the full-screen program received through the feed. */
export interface LiveTerminalWheelReports {
  readonly up: number;
  readonly down: number;
}

export class LiveTerminalSimulator {
  /** The feed a `TerminalSession` renders: the program's output, and its input. */
  readonly feed: TerminalFeed;

  constructor(options: LiveTerminalSimulatorOptions) {
    void options;
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator is not implemented");
  }

  /** Steps the program has taken. */
  get ticks(): number {
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator.ticks is not implemented");
  }

  /** Wheel reports the full-screen program has received (always zero in `scroll` mode). */
  get wheelReports(): LiveTerminalWheelReports {
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator.wheelReports is not implemented");
  }

  /**
   * Everything the program read from the feed's input (keystrokes, wheel reports), decoded, in order.
   * The terminal's grid report (`ESC ] resize;<cols>;<rows> BEL`) is not among it: the PTY bridge
   * consumes that report before the program sees input, and so does the simulator.
   */
  get inputReceived(): string {
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator.inputReceived is not implemented");
  }

  /** Advance the program `steps` steps (default one), writing each step's output to the feed. */
  tick(steps = 1): void {
    void steps;
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator.tick is not implemented");
  }

  /** Tick every `intervalMs` until {@link stop} — for stories only. */
  start(intervalMs: number): void {
    void intervalMs;
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator.start is not implemented");
  }

  /** Stop the timer {@link start} began. */
  stop(): void {
    // TODO(live-scrollback): implement
    throw new Error("TODO(live-scrollback): LiveTerminalSimulator.stop is not implemented");
  }
}
