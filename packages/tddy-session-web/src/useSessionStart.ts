/**
 * A start as its view reads it (`#start-tab` 5/8), all on the host that runs it: its log lines
 * (`useTaskLog`), its steps folded from their tags, its task's state (`TaskService.GetTask`, read on
 * mount and again when the log ends or says how the start ended — never polled), Cancel
 * (`CancelTask`) and Dismiss (`DismissSessionStart`, n4's hook).
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useDaemonClientFor } from "tddy-client-web";
import { TaskService, TaskStatusProto } from "tddy-client-web/gen/tasks_pb";
import { startProgressFromLog } from "tddy-session-create-web";
import type { StartProgressState } from "tddy-session-create-web";
import { useTaskLog, type TaskLogLineView } from "tddy-workspace-web";
import { useDismissSessionStart, type DismissOutcome } from "./useDismissSessionStart";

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

interface TaskRead {
  state: SessionStartViewState;
  error: string;
  sessionId: string;
}

const UNKNOWN_READ: TaskRead = { state: "unknown", error: "", sessionId: "" };

/** The session a succeeded start's log names, from its `start.end` line; `""` until it does. */
function sessionIdFromLog(lines: readonly TaskLogLineView[]): string {
  for (const line of lines) {
    if (line.tag?.kind === "start.end" && line.tag.attributes?.state === "succeeded") {
      return line.tag.attributes.session_id ?? "";
    }
  }
  return "";
}

/** The failure a failed start's log names, from its `start.end` line; `""` until it does. */
function errorFromLog(lines: readonly TaskLogLineView[]): string {
  for (const line of lines) {
    if (line.tag?.kind === "start.end" && line.tag.attributes?.state === "failed") {
      return line.tag.attributes.error ?? "";
    }
  }
  return "";
}

function sessionIdFromResultJson(resultJson: string): string {
  if (!resultJson) return "";
  try {
    const parsed = JSON.parse(resultJson) as Record<string, unknown>;
    const value = parsed.session_id ?? parsed.sessionId;
    return typeof value === "string" ? value : "";
  } catch {
    return "";
  }
}

/** Read and act on the start `taskId` running on `host`. */
export function useSessionStart(args: { taskId: string; host: string; sessionToken: string }): UseSessionStart {
  const { taskId, host, sessionToken } = args;
  const log = useTaskLog({ taskId, daemonInstanceId: host });
  const taskClient = useDaemonClientFor(TaskService, host ? host : null);
  const dismissStart = useDismissSessionStart(sessionToken);
  const [read, setRead] = useState<TaskRead>(UNKNOWN_READ);
  const readGeneration = useRef(0);

  const progress = useMemo(() => startProgressFromLog(log.lines), [log.lines]);
  const logSessionId = useMemo(() => sessionIdFromLog(log.lines), [log.lines]);
  const logError = useMemo(() => errorFromLog(log.lines), [log.lines]);
  const endLineCount = useMemo(
    () => log.lines.filter((line) => line.tag?.kind === "start.end").length,
    [log.lines],
  );
  const logEnded =
    log.status === TaskStatusProto.TASK_STATUS_COMPLETED ||
    log.status === TaskStatusProto.TASK_STATUS_FAILED ||
    log.status === TaskStatusProto.TASK_STATUS_CANCELLED;

  const readTask = useCallback(async (): Promise<void> => {
    if (!taskClient || !taskId) {
      setRead(UNKNOWN_READ);
      return;
    }
    const generation = ++readGeneration.current;
    try {
      const response = await taskClient.getTask({ sessionToken, taskId, daemonInstanceId: "" });
      if (readGeneration.current !== generation) return;
      const task = response.task;
      if (!task) {
        setRead(UNKNOWN_READ);
        return;
      }
      const fromResult = sessionIdFromResultJson(task.resultJson ?? "");
      switch (task.status) {
        case TaskStatusProto.TASK_STATUS_COMPLETED:
          setRead({ state: "succeeded", error: "", sessionId: fromResult });
          break;
        case TaskStatusProto.TASK_STATUS_FAILED:
          setRead({ state: "failed", error: task.errorMessage ?? "", sessionId: "" });
          break;
        case TaskStatusProto.TASK_STATUS_CANCELLED:
          setRead({ state: "cancelled", error: "", sessionId: "" });
          break;
        case TaskStatusProto.TASK_STATUS_UNKNOWN:
          setRead(UNKNOWN_READ);
          break;
        default:
          setRead({ state: "running", error: "", sessionId: "" });
          break;
      }
    } catch {
      if (readGeneration.current !== generation) return;
      setRead(UNKNOWN_READ);
    }
  }, [taskClient, taskId, sessionToken]);

  // Read on mount, and again when the log says the start ended or the log itself ends.
  useEffect(() => {
    void readTask();
  }, [readTask, endLineCount, logEnded]);

  const cancel = useCallback(async (): Promise<void> => {
    if (!taskClient || !taskId) return;
    try {
      await taskClient.cancelTask({ sessionToken, taskId, daemonInstanceId: "" });
    } catch {
      // The view keeps showing the start as it is; its log and task read say what happened next.
    }
  }, [taskClient, taskId, sessionToken]);

  const dismiss = useCallback(async (): Promise<DismissOutcome> => {
    return dismissStart({
      taskId,
      daemonInstanceId: host,
      projectId: "",
      label: "",
      state: read.state === "cancelled" ? "cancelled" : "failed",
      latestLine: "",
      error: read.error,
      sessionId: read.sessionId,
      startedUnixMs: 0,
    });
  }, [dismissStart, taskId, host, read.state, read.error, read.sessionId]);

  return {
    lines: log.lines,
    progress,
    state: read.state,
    error: read.state === "failed" ? read.error || logError : read.error,
    sessionId: read.sessionId || logSessionId,
    cancel,
    dismiss,
  };
}
