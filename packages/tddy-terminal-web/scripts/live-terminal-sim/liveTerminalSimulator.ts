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
 *   (`frame N` at the top of the constructor grid, the wheel reports it has received on its last
 *   row), and it parses SGR wheel reports written to its stream, so `wheel up: U down: D` shows on
 *   screen and `wheelReports` exposes the count.
 *
 * The program sits on the far side of a PTY bridge, so the terminal's grid report
 * (`ESC ] resize;<cols>;<rows> BEL`) never reaches it — the bridge consumes that report, and so does
 * the simulator. A resize is likewise invisible to the program: it keeps drawing on the grid it was
 * constructed with, the way a program that never handles SIGWINCH would.
 *
 * Docs: packages/tddy-terminal-web/docs/terminal-session.md
 */

import type {
  TerminalFeed,
  TerminalFrame,
  TerminalHistoryFetcher,
  TerminalStream,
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

/** The grid report the terminal emits the moment it is laid out; the PTY bridge consumes it. */
const GRID_REPORT = /\x1b\]resize;\d+;\d+\x07/g;
/** SGR-encoded wheel report: button 64 is wheel up, 65 wheel down. */
const SGR_WHEEL_REPORT = /\x1b\[<(\d+);\d+;\d+[Mm]/g;
const WHEEL_UP_BUTTON = 64;
const WHEEL_DOWN_BUTTON = 65;

const ALTERNATE_SCREEN_WITH_MOUSE_TRACKING = "\x1b[?1049h\x1b[?1002h\x1b[?1006h";
/** Home the cursor and clear the screen: a full-screen program repaints the whole frame. */
const REPAINT = "\x1b[H\x1b[2J";

export class LiveTerminalSimulator {
  /** The feed a `TerminalSession` renders: the program's output, and its input. */
  readonly feed: TerminalFeed;

  private readonly mode: LiveTerminalMode;
  private readonly cols: number;
  private readonly rows: number;
  private readonly outputListeners: ((frame: TerminalFrame) => void)[] = [];
  private readonly decoder = new TextDecoder();
  private readonly encoder = new TextEncoder();

  private tickCount = 0;
  private wheelUps = 0;
  private wheelDowns = 0;
  private input = "";
  private timer: ReturnType<typeof setInterval> | null = null;

  constructor(options: LiveTerminalSimulatorOptions) {
    this.mode = options.mode;
    this.cols = options.cols ?? 80;
    this.rows = options.rows ?? 24;
    const stream: TerminalStream = {
      send: (bytes) => this.receive(this.decoder.decode(bytes)),
      onMessage: (fn) => {
        this.outputListeners.push(fn);
      },
      close: () => {},
    };
    this.feed = {
      stream,
      ...(options.history ? { history: options.history } : {}),
    };
  }

  /** Steps the program has taken. */
  get ticks(): number {
    return this.tickCount;
  }

  /** Wheel reports the full-screen program has received (always zero in `scroll` mode). */
  get wheelReports(): LiveTerminalWheelReports {
    return { up: this.wheelUps, down: this.wheelDowns };
  }

  /**
   * Everything the program read from the feed's input (keystrokes, wheel reports), decoded, in order.
   * The terminal's grid report (`ESC ] resize;<cols>;<rows> BEL`) is not among it: the PTY bridge
   * consumes that report before the program sees input, and so does the simulator.
   */
  get inputReceived(): string {
    return this.input;
  }

  /** Advance the program `steps` steps (default one), writing each step's output to the feed. */
  tick(steps = 1): void {
    for (let step = 0; step < steps; step += 1) {
      this.tickCount += 1;
      if (this.mode === "scroll") {
        // A line break precedes every line but the first, so the cursor rests at the end of the
        // newest line and the earlier ones scroll off the top.
        const prefix = this.tickCount === 1 ? "" : "\r\n";
        this.emit(`${prefix}line ${String(this.tickCount).padStart(5, "0")}`);
      } else {
        const enterAlternateScreen = this.tickCount === 1 ? ALTERNATE_SCREEN_WITH_MOUSE_TRACKING : "";
        this.emit(`${enterAlternateScreen}${REPAINT}${this.frame()}`);
      }
    }
  }

  /** Tick every `intervalMs` until {@link stop} — for stories only. */
  start(intervalMs: number): void {
    if (this.timer !== null) clearInterval(this.timer);
    this.timer = setInterval(() => this.tick(), intervalMs);
  }

  /** Stop the timer {@link start} began. */
  stop(): void {
    if (this.timer === null) return;
    clearInterval(this.timer);
    this.timer = null;
  }

  /** One repaint of the full-screen program: its step count, and the wheel reports received on the
   *  grid's last row, where a TUI keeps its status line. */
  private frame(): string {
    const report = `wheel up: ${this.wheelUps} down: ${this.wheelDowns}`;
    // Both lines clipped to the program's grid width, the way a TUI paints inside its cells; the
    // report line is parked on the last row, out of the frame's content area.
    return [
      `frame ${this.tickCount}`.slice(0, this.cols),
      `\x1b[${this.rows};1H${report.slice(0, this.cols)}`,
    ].join("\r\n");
  }

  private emit(data: string): void {
    const frame: TerminalFrame = { data: this.encoder.encode(data), endOffset: 0n, atOldest: false };
    for (const listener of this.outputListeners) listener(frame);
  }

  /** Input arriving from the terminal, consumed the way the PTY bridge hands it to the program. */
  private receive(text: string): void {
    const withoutGridReport = text.replace(GRID_REPORT, "");
    for (const match of withoutGridReport.matchAll(SGR_WHEEL_REPORT)) {
      if (match[1] === String(WHEEL_UP_BUTTON)) this.wheelUps += 1;
      if (match[1] === String(WHEEL_DOWN_BUTTON)) this.wheelDowns += 1;
    }
    this.input += withoutGridReport;
  }
}
