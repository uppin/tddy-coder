/**
 * In-memory `tasks.TaskService` backend + fixtures for the TasksDrawerScreen acceptance tests.
 *
 * `TaskService` is daemon-level RPC (`useDaemonClient`, see `../../../src/rpc/selectedDaemon`),
 * so tests route it through `anInMemoryRpcBackend()` + `mountWithRecordingLiveKitRpc` — the
 * fluent-tests-preferred in-memory fake — rather than wire-level `cy.intercept`, which can only
 * see HTTP traffic and would never observe LiveKit-transport RPC.
 */

import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { AuthService } from "tddy-client-web/gen/auth_pb";
import {
  CancelTaskResponseSchema,
  LogStreamProto,
  ReadTaskOutputResponseSchema,
  TaskLogLineSchema,
  type ReadTaskOutputRequest,
  type TaskLogLine,
  TaskChannelInfoSchema,
  TaskInfoSchema,
  TaskListEventSchema,
  TaskOutputEventSchema,
  TaskService,
  TaskStatusProto,
  ChannelKindProto,
  type TaskInfo,
  type TaskListEvent,
} from "tddy-client-web/gen/tasks_pb";
import { aGitHubUser } from "./responses";

// ---------------------------------------------------------------------------
// TaskInfo factory
// ---------------------------------------------------------------------------

export interface TaskInfoOverrides {
  taskId?: string;
  kind?: string;
  status?: TaskStatusProto;
  exitCode?: number;
  errorMessage?: string;
  createdUnixMs?: bigint;
  channels?: Array<{ channelId: string; name: string; kind?: ChannelKindProto; acceptsInput?: boolean }>;
}

export function aTaskInfo(overrides: TaskInfoOverrides = {}): TaskInfo {
  return create(TaskInfoSchema, {
    taskId: overrides.taskId ?? "task-00000000-0000-0000-0000-000000000001",
    kind: overrides.kind ?? "shell",
    status: overrides.status ?? TaskStatusProto.TASK_STATUS_RUNNING,
    exitCode: overrides.exitCode ?? 0,
    errorMessage: overrides.errorMessage ?? "",
    createdUnixMs: overrides.createdUnixMs ?? BigInt(Date.now() - 60_000),
    channels: (overrides.channels ?? [{ channelId: "0", name: "stdout" }]).map((ch) =>
      create(TaskChannelInfoSchema, {
        channelId: ch.channelId,
        name: ch.name,
        kind: ch.kind ?? ChannelKindProto.CHANNEL_KIND_COMBINED,
        acceptsInput: ch.acceptsInput ?? false,
      })
    ),
  });
}

/** A snapshot `task_added` event (part of `WatchTaskList`'s initial snapshot). */
export function snapshotTaskAdded(task: TaskInfo): TaskListEvent {
  return create(TaskListEventSchema, {
    isSnapshot: true,
    event: { case: "taskAdded", value: task },
  });
}

/** A live (post-snapshot) `task_added` event. */
export function liveTaskAdded(task: TaskInfo): TaskListEvent {
  return create(TaskListEventSchema, {
    isSnapshot: false,
    event: { case: "taskAdded", value: task },
  });
}

/** A live (post-snapshot) `task_updated` event. */
export function liveTaskUpdated(task: TaskInfo): TaskListEvent {
  return create(TaskListEventSchema, {
    isSnapshot: false,
    event: { case: "taskUpdated", value: task },
  });
}

// ---------------------------------------------------------------------------
// In-memory TaskService backend
// ---------------------------------------------------------------------------

/**
 * In-memory `TaskService` backend: `watchTaskList` replays `watchTaskListEvents` (snapshot + any
 * live events) as soon as the stream opens; `watchTask` replays `watchTaskOutput` (when given) for
 * whichever channel the caller asks for; `cancelTask` always succeeds and records every call in
 * `cancelTaskCalls` (for tests asserting cancel was invoked).
 */
export function aTaskServiceBackend(options: {
  watchTaskListEvents: TaskListEvent[];
  watchTaskOutput?: string;
}): InMemoryRpcBackend & { cancelTaskCalls: { taskId: string }[] } {
  const cancelTaskCalls: { taskId: string }[] = [];
  const backend = anInMemoryRpcBackend()
    .implement(AuthService, {
      getAuthStatus: async () => ({ authenticated: true, user: aGitHubUser() }),
    })
    .implement(TaskService, {
      watchTaskList: async function* () {
        for (const event of options.watchTaskListEvents) yield event;
      },
      watchTask: async function* (req) {
        if (options.watchTaskOutput === undefined) return;
        yield create(TaskOutputEventSchema, {
          channelId: req.channelId,
          data: new TextEncoder().encode(options.watchTaskOutput),
          isReplay: true,
          status: TaskStatusProto.TASK_STATUS_COMPLETED,
        });
      },
      cancelTask: async (req) => {
        cancelTaskCalls.push({ taskId: req.taskId });
        return create(CancelTaskResponseSchema, { ok: true, message: "" });
      },
    });
  return Object.assign(backend, { cancelTaskCalls });
}

// ---------------------------------------------------------------------------
// Scripted task line log (#host-roster 2/10)
// ---------------------------------------------------------------------------

/** A log line at `offset`. */
export function aLogLine(
  offset: number,
  text: string,
  stream: LogStreamProto = LogStreamProto.LOG_STREAM_STDOUT,
): TaskLogLine {
  return create(TaskLogLineSchema, { offset: BigInt(offset), unixMs: 1_796_000_000_000n + BigInt(offset), stream, text });
}

/** `count` stdout lines `line 0` … `line <count-1>`. */
export function logLines(count: number): TaskLogLine[] {
  return Array.from({ length: count }, (_, n) => aLogLine(n, `line ${n}`));
}

/** The task's log as the in-memory backend serves it; the test appends lines and ends the task. */
export interface ScriptedTaskLog {
  lines: TaskLogLine[];
  readCalls: ReadTaskOutputRequest[];
  append(text: string, stream?: LogStreamProto): void;
  finish(status: TaskStatusProto, exitCode?: number, errorMessage?: string): void;
}

/**
 * A `TaskService` serving one task's line log: `readTaskOutput` answers a tail or an offset window
 * of `log.lines`; `watchTask` on channel `log` replays from `fromOffset`, then yields each line the
 * test `append`s, then the status event `finish` sends; `watchTaskList` lists the task.
 */
export function aTaskLogBackend(
  task: TaskInfo,
  initialLines: TaskLogLine[],
): InMemoryRpcBackend & { log: ScriptedTaskLog } {
  const waiters: Array<() => void> = [];
  const wake = () => waiters.splice(0).forEach((w) => w());
  let ended: { status: TaskStatusProto; exitCode: number; errorMessage: string } | undefined;
  const log: ScriptedTaskLog = {
    lines: [...initialLines],
    readCalls: [],
    append(text, stream = LogStreamProto.LOG_STREAM_STDOUT) {
      log.lines.push(aLogLine(log.lines.length, text, stream));
      wake();
    },
    finish(status, exitCode = 0, errorMessage = "") {
      ended = { status, exitCode, errorMessage };
      wake();
    },
  };
  const nextOffset = () => BigInt(log.lines.length);
  const infoNow = () =>
    create(TaskInfoSchema, {
      ...task,
      status: ended?.status ?? task.status,
      exitCode: ended?.exitCode ?? task.exitCode,
      errorMessage: ended?.errorMessage ?? task.errorMessage,
      logNextOffset: nextOffset(),
    });
  const backend = anInMemoryRpcBackend()
    .implement(AuthService, {
      getAuthStatus: async () => ({ authenticated: true, user: aGitHubUser() }),
    })
    .implement(TaskService, {
      watchTaskList: async function* () {
        yield snapshotTaskAdded(infoNow());
      },
      readTaskOutput: async (req) => {
        log.readCalls.push(req);
        const all = log.lines;
        const window =
          req.fromOffset !== undefined
            ? all.filter((l) => l.offset >= req.fromOffset!).slice(0, req.limit || all.length)
            : all.slice(Math.max(all.length - req.tail, 0));
        return create(ReadTaskOutputResponseSchema, {
          task: infoNow(),
          lines: window,
          firstOffset: 0n,
          nextOffset: nextOffset(),
          truncatedBefore: false,
        });
      },
      watchTask: async function* (req) {
        let sent = Number(req.fromOffset ?? 0n);
        for (;;) {
          while (sent < log.lines.length) {
            yield create(TaskOutputEventSchema, {
              channelId: req.channelId,
              isReplay: false,
              logLine: log.lines[sent],
            });
            sent += 1;
          }
          if (ended) {
            yield create(TaskOutputEventSchema, { channelId: req.channelId, status: ended.status });
            return;
          }
          await new Promise<void>((resolve) => waiters.push(resolve));
        }
      },
    });
  return Object.assign(backend, { log });
}
