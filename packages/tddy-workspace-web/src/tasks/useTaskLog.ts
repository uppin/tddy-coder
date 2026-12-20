// A task's line log, followed live: the last `pageSize` lines first (`ReadTaskOutput{tail}`), then
// each new line (`WatchTask{channelId: "log", fromOffset}`), earlier pages on demand
// (`ReadTaskOutput{fromOffset, limit}`), the task's end state, and a bounded window of at most
// `maxLines` lines in memory.
//
// The LiveKit transport ignores `AbortSignal` on server streams (see
// docs/dev/todo/2026-09-15-rpcservice-has-no-cancellation-surface.md), so every event from an
// abandoned subscription is dropped by the subscription's own `alive` guard rather than trusted to
// the abort.
//
// Feature: docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md

import { useCallback, useEffect, useRef, useState } from "react";
import {
  LogStreamProto,
  TaskService,
  TaskStatusProto,
  type TaskLogLine,
  type TaskLogTag,
} from "tddy-client-web/gen/tasks_pb";
import { tddyDebug, useAuth, useDaemonClient, useDaemonClientFor } from "tddy-client-web";

const dbg = tddyDebug("tddy:workspace");

/** The log channel's id in `TaskInfo.channels`. */
export const TASK_LOG_CHANNEL_ID = "log";

/** Lines read per page. */
export const DEFAULT_TASK_LOG_PAGE_SIZE = 200;

/** Lines kept in memory before the oldest are dropped (re-loadable with `loadEarlier`). */
export const DEFAULT_TASK_LOG_MAX_LINES = 5_000;

export type TaskLogStream = "stdout" | "stderr" | "info";

export interface TaskLogLineView {
  offset: bigint;
  unixMs: bigint;
  stream: TaskLogStream;
  text: string;
  /** What the line reports, when its writer tagged it (`#start-tab` 1/8); absent on plain lines. */
  tag?: TaskLogTag;
}

export interface UseTaskLogArgs {
  taskId: string;
  /** The daemon holding the task; empty or absent for the selected daemon. */
  daemonInstanceId?: string;
  pageSize?: number;
  maxLines?: number;
}

export interface UseTaskLog {
  lines: TaskLogLineView[];
  /** The offset of the first line in `lines`. */
  firstOffset: bigint;
  /** Whether lines before `firstOffset` can still be loaded. */
  hasEarlier: boolean;
  loadEarlier(): Promise<void>;
  status: TaskStatusProto;
  exitCode?: number;
  errorMessage?: string;
  /** Whether new lines are being followed (the reader is at the end). */
  following: boolean;
  setFollowing(following: boolean): void;
  /** Why the log could not be read. */
  error?: string;
}

function streamOf(line: TaskLogLine): TaskLogStream {
  switch (line.stream) {
    case LogStreamProto.LOG_STREAM_STDERR:
      return "stderr";
    case LogStreamProto.LOG_STREAM_STDOUT:
      return "stdout";
    default:
      return "info";
  }
}

function viewOf(line: TaskLogLine): TaskLogLineView {
  // TODO(progress-tab): carry `line.tag` — the start view folds its steps from the tags.
  return { offset: line.offset, unixMs: line.unixMs, stream: streamOf(line), text: line.text };
}

/** A read response's task state, as `ReadTaskOutputResponse.task` reports it. */
interface ReadTaskState {
  status: TaskStatusProto;
  exitCode: number;
  errorMessage: string;
}

/** One log state: the held lines, whether earlier ones exist, and the task's state. */
interface TaskLogState {
  lines: TaskLogLineView[];
  hasEarlier: boolean;
  status: TaskStatusProto;
  exitCode?: number;
  errorMessage?: string;
  error?: string;
}

const EMPTY: TaskLogState = {
  lines: [],
  hasEarlier: false,
  status: TaskStatusProto.TASK_STATUS_UNKNOWN,
};

const TERMINAL_STATUSES: ReadonlySet<TaskStatusProto> = new Set([
  TaskStatusProto.TASK_STATUS_COMPLETED,
  TaskStatusProto.TASK_STATUS_FAILED,
  TaskStatusProto.TASK_STATUS_CANCELLED,
]);

/** Merge freshly read lines with the ones already held, oldest first, bounded to `maxLines`. */
function mergeLines(held: TaskLogLineView[], read: TaskLogLineView[], maxLines: number): TaskLogLineView[] {
  const byOffset = new Map(held.map((line) => [line.offset, line]));
  for (const line of read) byOffset.set(line.offset, line);
  const merged = [...byOffset.values()].sort((a, b) => (a.offset < b.offset ? -1 : a.offset > b.offset ? 1 : 0));
  return merged.length > maxLines ? merged.slice(merged.length - maxLines) : merged;
}

/** A log holds earlier lines while its first held line is past the log's true start, offset 0. */
function holdsEarlierLines(lines: TaskLogLineView[]): boolean {
  return lines.length > 0 && lines[0].offset > 0n;
}

/**
 * Subscribe to a task's log and expose its lines, paging and follow controls.
 *
 * The subscription opens with a tail read (`ReadTaskOutput{tail: pageSize}`) whose `next_offset`
 * the watch resumes from (`WatchTask{channelId: "log", fromOffset}`), appends live lines, reads the
 * task's final state once the log ends, and pages backwards on `loadEarlier`. A log whose first
 * held line is past offset 0 has earlier lines to load — either the reader paged forward or the
 * daemon's cap dropped the oldest ones.
 */
export function useTaskLog(args: UseTaskLogArgs): UseTaskLog {
  const { taskId, daemonInstanceId, pageSize = DEFAULT_TASK_LOG_PAGE_SIZE, maxLines = DEFAULT_TASK_LOG_MAX_LINES } =
    args;
  // An empty or absent id names the selected daemon; an explicit one names its own host.
  // Both hooks run on every render so the hook order holds; the unneeded client is discarded.
  const explicitClient = useDaemonClientFor(TaskService, daemonInstanceId ? daemonInstanceId : null);
  const selectedClient = useDaemonClient(TaskService);
  const client = daemonInstanceId ? explicitClient : selectedClient;
  const { sessionToken } = useAuth();
  const token = sessionToken ?? "";

  const [state, setState] = useState<TaskLogState>(EMPTY);
  const [following, setFollowing] = useState(true);

  // The async read paths (load earlier, the end-of-log refresh) need what is currently held and how
  // wide the window may grow; refs keep them out of the subscription effect's dependencies. The
  // generation invalidates an in-flight read whose subscription has since been replaced.
  const stateRef = useRef(state);
  stateRef.current = state;
  const maxLinesRef = useRef(maxLines);
  maxLinesRef.current = maxLines;
  const generationRef = useRef(0);
  const loadingEarlierRef = useRef(false);

  useEffect(() => {
    if (!client || !taskId || !token) {
      setState(EMPTY);
      return;
    }

    // A subscription drops every event that is not its own: the LiveKit transport keeps an
    // abandoned stream delivering after the effect that opened it is gone.
    const generation = ++generationRef.current;
    let alive = true;
    const controller = new AbortController();
    // One end-of-log refresh per subscription: the terminal status event carries no exit code or
    // error message, so the task's final state is read back once the log is over.
    let refreshedAtEnd = false;

    const stillCurrent = () => alive && generationRef.current === generation;

    const applyRead = (
      response: { lines: TaskLogLine[]; task?: ReadTaskState },
      replace: boolean,
    ) => {
      if (!stillCurrent()) return;
      const read = response.lines.map(viewOf);
      setState((prev) => {
        const lines = replace ? read : mergeLines(prev.lines, read, maxLinesRef.current);
        return {
          lines,
          hasEarlier: holdsEarlierLines(lines),
          status: response.task?.status ?? prev.status,
          exitCode: response.task?.exitCode ?? prev.exitCode,
          errorMessage: response.task?.errorMessage ? response.task.errorMessage : prev.errorMessage,
        };
      });
    };

    const readTail = async (): Promise<void> => {
      const response = await client.readTaskOutput({
        sessionToken: token,
        taskId,
        daemonInstanceId: "",
        limit: 0,
        tail: pageSize,
      });
      applyRead(response, false);
    };

    // The status event and the stream's own end both mean the task is over; read its final exit
    // code and error message once.
    const refreshAtEnd = async (): Promise<void> => {
      if (refreshedAtEnd || !stillCurrent()) return;
      refreshedAtEnd = true;
      try {
        await readTail();
      } catch (err) {
        dbg("useTaskLog: end-of-log read failed: %o", err);
      }
    };

    (async () => {
      try {
        const opened = await client.readTaskOutput({
          sessionToken: token,
          taskId,
          daemonInstanceId: "",
          limit: 0,
          tail: pageSize,
        });
        if (!stillCurrent()) return;
        applyRead(opened, true);
        for await (const event of client.watchTask(
          {
            sessionToken: token,
            taskId,
            channelId: TASK_LOG_CHANNEL_ID,
            daemonInstanceId: "",
            fromOffset: opened.nextOffset,
          },
          { signal: controller.signal },
        )) {
          if (!stillCurrent()) break;
          if (event.logLine) {
            const line = viewOf(event.logLine);
            setState((prev) => {
              const lines = mergeLines(prev.lines, [line], maxLinesRef.current);
              return { ...prev, lines, hasEarlier: holdsEarlierLines(lines) };
            });
          } else if (event.status !== TaskStatusProto.TASK_STATUS_UNKNOWN) {
            setState((prev) => ({ ...prev, status: event.status }));
            // Only a terminal status ends the log: a non-terminal one must not consume the
            // single end-of-log refresh whose read carries the final exit code and error.
            if (TERMINAL_STATUSES.has(event.status)) await refreshAtEnd();
          }
        }
        await refreshAtEnd();
      } catch (err) {
        if (stillCurrent() && !(err instanceof DOMException && err.name === "AbortError")) {
          dbg("useTaskLog: error: %o", err);
          setState((prev) => ({ ...prev, error: String(err) }));
        }
      }
    })();

    return () => {
      alive = false;
      controller.abort();
    };
  }, [client, token, taskId, pageSize]);

  const loadEarlier = useCallback(async (): Promise<void> => {
    if (loadingEarlierRef.current) return;
    loadingEarlierRef.current = true;
    const generation = generationRef.current;
    try {
      const held = stateRef.current;
      const first = held.lines[0]?.offset;
      if (first === undefined || first === 0n || !client) return;
      const fromOffset = first > BigInt(pageSize) ? first - BigInt(pageSize) : 0n;
      const response = await client.readTaskOutput({
        sessionToken: token,
        taskId,
        daemonInstanceId: "",
        fromOffset,
        limit: pageSize,
        tail: 0,
      });
      if (generationRef.current !== generation) return;
      const read = response.lines.map(viewOf);
      setState((prev) => {
        const lines = mergeLines(prev.lines, read, maxLinesRef.current);
        return { ...prev, lines, hasEarlier: holdsEarlierLines(lines) };
      });
    } catch (err) {
      if (err instanceof DOMException && err.name === "AbortError") return;
      dbg("useTaskLog: loadEarlier failed: %o", err);
      setState((prev) => ({ ...prev, error: String(err) }));
    } finally {
      loadingEarlierRef.current = false;
    }
  }, [client, token, taskId, pageSize]);

  return {
    lines: state.lines,
    firstOffset: state.lines[0]?.offset ?? 0n,
    hasEarlier: state.hasEarlier,
    loadEarlier,
    status: state.status,
    exitCode: state.exitCode,
    errorMessage: state.errorMessage,
    following,
    setFollowing,
    error: state.error,
  };
}
