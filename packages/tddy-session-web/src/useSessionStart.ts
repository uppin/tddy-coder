/**
 * A start as its view reads it (`#start-tab` 5/8), all on the host that runs it: its log lines
 * (`useTaskLog`), its steps folded from their tags, its task's state (`TaskService.GetTask`, read on
 * mount and again when the log ends or says how the start ended — never polled), Cancel
 * (`CancelTask`) and Dismiss (`DismissSessionStart`, n4's hook).
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md
 */

import { NO_START_PROGRESS, type StartProgressState } from "tddy-session-create-web";
import type { TaskLogLineView } from "tddy-workspace-web";
import type { DismissOutcome } from "./useDismissSessionStart";

/** Where the start is; `unknown` until its host answers, and when its host does not hold it. */
export type SessionStartViewState = "running" | "succeeded" | "failed" | "cancelled" | "unknown";

export interface UseSessionStart {
  lines: TaskLogLineView[];
  progress: StartProgressState;
  state: SessionStartViewState;
  /** Why it failed; `""` otherwise. */
  error: string;
  /** The session it created; `""` until it succeeded. */
  sessionId: string;
  /** Cancel the start on its host. */
  cancel(): Promise<void>;
  /** Dismiss the ended start on its host. */
  dismiss(): Promise<DismissOutcome>;
}

/** Read and act on the start `taskId` running on `host`. */
export function useSessionStart(args: { taskId: string; host: string; sessionToken: string }): UseSessionStart {
  // TODO(progress-tab): implement
  void args;
  return {
    lines: [],
    progress: NO_START_PROGRESS,
    state: "unknown",
    error: "",
    sessionId: "",
    cancel: async () => {},
    dismiss: async () => ({ dismissed: false, reason: "not implemented" }),
  };
}
