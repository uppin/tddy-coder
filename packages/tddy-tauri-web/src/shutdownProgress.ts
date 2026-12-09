/**
 * The host application's quit, as a page sees it (`#hard-stop` 5/5).
 *
 * When Tddy Desktop quits with agents still running, it holds the quit while each agent's
 * termination task runs. It relays what remains on {@link SHUTDOWN_PROGRESS_EVENT} after every
 * change. The page shows the shutdown dialog while a report names any task, and its Force quit
 * invokes {@link FORCE_QUIT_COMMAND}, which cancels every remaining task: each agent is SIGKILLed
 * at once, then the app exits.
 *
 * Host side: `packages/tddy-desktop/src-tauri/src/quit_flow.rs`.
 * PRD: docs/ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md
 */

/** The event the host relays each progress report on, and the command Force quit invokes. */
export const SHUTDOWN_PROGRESS_EVENT = "tddy://shutdown-progress";
export const FORCE_QUIT_COMMAND = "tddy_force_quit";

/** One termination task still running. */
export interface ShutdownTaskRow {
  sessionId: string;
  /** The session's display label. */
  label: string;
  taskId: string;
  /** The task's current step: "waiting for exit", "capturing", … */
  step: string;
  elapsedMs: number;
}

/** One progress report: every task the quit started, and those still running. */
export interface ShutdownProgress {
  total: number;
  remaining: ShutdownTaskRow[];
}

/** The host application's quit, as the dialog needs it. */
export interface ShutdownBridge {
  /** Hear every progress report until the returned function is called. */
  listen(onProgress: (progress: ShutdownProgress) => void): Promise<() => void>;
  /** Cancel every remaining termination and exit. */
  forceQuit(): Promise<void>;
}

/**
 * A progress report as the host sends it — `{ total, remaining: [{ session_id, label, task_id,
 * step, elapsed_ms }] }` — read into the page's shape. Throws on a payload that is not one.
 */
export function decodeShutdownProgress(payload: unknown): ShutdownProgress {
  // TODO(quit-dialog): implement
  void payload;
  throw new Error("TODO(quit-dialog): decodeShutdownProgress");
}

/** This application's quit. Only meaningful inside the host application. */
export function thisAppsShutdown(): ShutdownBridge {
  // TODO(quit-dialog): implement — listen on SHUTDOWN_PROGRESS_EVENT through decodeShutdownProgress,
  // invoke FORCE_QUIT_COMMAND, as nativeFileDrop.ts does.
  throw new Error("TODO(quit-dialog): thisAppsShutdown");
}
