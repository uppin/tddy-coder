// A task's line log, followed live: the last `pageSize` lines first (`ReadTaskOutput{tail}`), then
// each new line (`WatchTask{channelId: "log", fromOffset}`), earlier pages on demand
// (`ReadTaskOutput{fromOffset, limit}`), the task's end state, and a bounded window of at most
// `maxLines` lines in memory.
//
// Feature: docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md

import type { TaskStatusProto } from "tddy-client-web/gen/tasks_pb";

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

export function useTaskLog(args: UseTaskLogArgs): UseTaskLog {
  void args;
  // TODO(task-output-view): implement — tail read, follow, page earlier, end state, window bound.
  return {
    lines: [],
    firstOffset: 0n,
    hasEarlier: false,
    loadEarlier: async () => {},
    status: 0,
    following: true,
    setFollowing: () => {},
  };
}
