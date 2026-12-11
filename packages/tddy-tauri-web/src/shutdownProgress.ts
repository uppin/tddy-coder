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

import { invoke } from "@tauri-apps/api/core";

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
  if (typeof payload !== "object" || payload === null) {
    throw new Error("a shutdown progress report is an object");
  }
  const report = payload as Record<string, unknown>;
  if (typeof report["total"] !== "number") {
    throw new Error("a shutdown progress report names its total");
  }
  if (!Array.isArray(report["remaining"])) {
    throw new Error("a shutdown progress report names the tasks remaining");
  }
  return {
    total: report["total"],
    remaining: report["remaining"].map(decodeShutdownTaskRow),
  };
}

/** One row of a progress report, as the host sends it, read into the page's shape. */
function decodeShutdownTaskRow(payload: unknown): ShutdownTaskRow {
  if (typeof payload !== "object" || payload === null) {
    throw new Error("a shutdown task row is an object");
  }
  const row = payload as Record<string, unknown>;
  if (
    typeof row["session_id"] !== "string" ||
    typeof row["label"] !== "string" ||
    typeof row["task_id"] !== "string" ||
    typeof row["step"] !== "string" ||
    typeof row["elapsed_ms"] !== "number"
  ) {
    throw new Error("a shutdown task row names its session, label, task, step and elapsed time");
  }
  return {
    sessionId: row["session_id"],
    label: row["label"],
    taskId: row["task_id"],
    step: row["step"],
    elapsedMs: row["elapsed_ms"],
  };
}

/** This application's quit. Only meaningful inside the host application. */
export function thisAppsShutdown(): ShutdownBridge {
  return {
    // `async`, so an application that cannot be listened to — `getCurrentWebview` throws when
    // the host injected no webview metadata — rejects the subscription rather than throwing
    // into its caller. Reached late, so `bun test` never loads the webview entrypoint: its
    // `SERIALIZE_TO_IPC_FN` re-export has no bun-loadable binding, and only a quit calls it.
    listen: async (onProgress) => {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      return getCurrentWebview().listen<unknown>(SHUTDOWN_PROGRESS_EVENT, (event) =>
        onProgress(decodeShutdownProgress(event.payload)),
      );
    },
    forceQuit: () => invoke(FORCE_QUIT_COMMAND),
  };
}
