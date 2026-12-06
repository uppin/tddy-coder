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

/** The console method names the capture hooks, each also a captured level. */
const CONSOLE_LEVELS = ["debug", "log", "info", "warn", "error"] as const;

/** A console call's line: not a `debug` namespace. */
const CONSOLE_NAMESPACE = "console";

/** A `v2.…` daemon session token, redacted before a line is stored. */
const DAEMON_TOKEN = /v2\.\S+/g;

/** A `Bearer …` credential, redacted after its word is kept. */
const BEARER_TOKEN = /Bearer \S+/g;

/** A capture over `targets`, holding at most `capacity` lines. */
export function createLogCapture(targets: CaptureTargets, capacity: number = LOG_CAPTURE_CAPACITY): LogCapture {
  const lines: CapturedLine[] = [];
  const namespaces = new Set<string>();
  let started = false;
  let nextSeq = 0;
  let hooked: {
    console: Partial<Record<(typeof CONSOLE_LEVELS)[number], unknown>>;
    debugLog: unknown;
  } | null = null;

  const capture = (level: CapturedLevel, namespace: string, args: unknown[]) => {
    if (!started) return;
    const text = redactSecrets(args.map(String).join(" "));
    if (namespace !== CONSOLE_NAMESPACE) namespaces.add(namespace);
    lines.push({
      seq: nextSeq,
      atUnixMs: targets.now?.() ?? Date.now(),
      level,
      namespace,
      text,
    });
    nextSeq += 1;
    if (lines.length > capacity) lines.splice(0, lines.length - capacity);
  };

  const captureConsole = (level: CapturedLevel) => (...args: unknown[]) => {
    capture(level, CONSOLE_NAMESPACE, args);
    const original = hooked?.console[level] as ((...args: unknown[]) => void) | undefined;
    original?.(...args);
  };

  const captureDebug = (...args: unknown[]) => {
    const formatted = args.map(String).join(" ");
    capture("debug", firstToken(formatted), [formatted]);
    const original = hooked?.debugLog as ((...args: unknown[]) => void) | undefined;
    original?.(...args);
  };

  return {
    start() {
      if (started) return;
      started = true;
      const console = {} as Partial<Record<(typeof CONSOLE_LEVELS)[number], unknown>>;
      for (const level of CONSOLE_LEVELS) {
        console[level] = targets.console[level];
        targets.console[level] = captureConsole(level);
      }
      const debugLog = targets.debug.log;
      targets.debug.log = captureDebug;
      hooked = { console, debugLog };
    },
    stop() {
      if (!started) return;
      for (const level of CONSOLE_LEVELS) {
        targets.console[level] = hooked?.console[level] as (typeof targets.console)[typeof level];
      }
      targets.debug.log = hooked?.debugLog as typeof targets.debug.log;
      hooked = null;
      started = false;
      lines.length = 0;
      namespaces.clear();
    },
    read(cursor: number, limit: number): CapturedPage {
      const kept = lines.filter((line) => line.seq >= cursor).slice(0, limit);
      const last = kept.at(-1);
      return {
        lines: kept,
        // The cursor never goes backwards, so a reader can always resume from what it got.
        nextCursor: last ? Math.max(cursor, last.seq + 1) : cursor,
      };
    },
    namespacesSeen(): readonly string[] {
      return [...namespaces].sort();
    },
  };
}

/** A formatted line's first whitespace-separated token — the `debug` namespace that prefixes it. */
function firstToken(formatted: string): string {
  return formatted.split(/\s/, 1)[0] ?? "";
}

/** `text` with daemon session tokens (`v2.…`) and `Bearer …` values replaced by `<redacted>`. */
export function redactSecrets(text: string): string {
  return text.replace(DAEMON_TOKEN, "<redacted>").replace(BEARER_TOKEN, "Bearer <redacted>");
}
