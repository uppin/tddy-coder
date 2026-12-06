/**
 * The page's log capture for the app debug tools (`#app-debug` n2): every `debug` namespace line and
 * every `console.*` call this page makes while it is attached with the tools effectively on, held in
 * a bounded ring buffer with a monotonic cursor, secrets redacted before a line is stored.
 *
 * Nothing is captured while detached or off; detaching clears the buffer.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

/** How many lines the buffer holds; the oldest go first. */
export const LOG_CAPTURE_CAPACITY = 2000;

export type CapturedLevel = "debug" | "log" | "info" | "warn" | "error";

/** One captured line, already redacted. */
export interface CapturedLine {
  /** Monotonic within one page load, starting at 0. */
  readonly seq: number;
  readonly atUnixMs: number;
  readonly level: CapturedLevel;
  /** The `debug` namespace, or `console` for a console call. */
  readonly namespace: string;
  readonly text: string;
}

/** A page of lines and the cursor to read on from. */
export interface CapturedPage {
  readonly lines: readonly CapturedLine[];
  readonly nextCursor: number;
}

/** What the capture hooks into: the page's console and the `debug` package's log function. */
export interface CaptureTargets {
  readonly console: Pick<Console, "debug" | "log" | "info" | "warn" | "error">;
  /**
   * The `debug` package's `createDebug` — the capture wraps its `log`. A line's namespace is read
   * from the `debug` instance it was logged through (`this.namespace`), or else from the formatted
   * line's first whitespace-separated token, which is how `debug` prefixes every line.
   */
  readonly debug: { log: (...args: unknown[]) => void };
  /** The clock lines are stamped with. */
  readonly now?: () => number;
}

export interface LogCapture {
  /** Start capturing into the buffer. Idempotent. */
  start(): void;
  /** Stop capturing and clear the buffer, restoring the hooked functions. */
  stop(): void;
  /** Lines from `cursor` (0 = the oldest still held), at most `limit`. */
  read(cursor: number, limit: number): CapturedPage;
  /** Every `debug` namespace seen since the capture started, sorted. */
  namespacesSeen(): readonly string[];
}

/** A capture over `targets`, holding at most `capacity` lines. */
export function createLogCapture(targets: CaptureTargets, capacity: number = LOG_CAPTURE_CAPACITY): LogCapture {
  void targets;
  void capacity;
  // TODO(logs): implement
  throw new Error("TODO(logs): implement createLogCapture");
}

/** `text` with daemon session tokens (`v2.…`) and `Bearer …` values replaced by `<redacted>`. */
export function redactSecrets(text: string): string {
  void text;
  // TODO(logs): implement
  throw new Error("TODO(logs): implement redactSecrets");
}
