// A task's line log: `TaskLogLines` renders it (stderr marked, "Load earlier", "Jump to latest",
// the end state); `TaskLogView` connects it to `useTaskLog`.
//
// Test ids: `task-log-view`, `task-log-line-<offset>` (with `data-stream`), `task-log-load-earlier`,
// `task-log-jump-latest`, `task-log-end-state`, `task-log-error`.
//
// Feature: docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md

import React from "react";
import type { TaskStatusProto } from "tddy-client-web/gen/tasks_pb";
import { useTaskLog, type TaskLogLineView, type UseTaskLogArgs } from "./useTaskLog";

export interface TaskLogLinesProps {
  lines: TaskLogLineView[];
  hasEarlier: boolean;
  onLoadEarlier(): void;
  status: TaskStatusProto;
  exitCode?: number;
  errorMessage?: string;
  following: boolean;
  onFollowingChange(following: boolean): void;
  error?: string;
}

/** The presentational log: lines, paging and follow controls, end state. */
export function TaskLogLines(props: TaskLogLinesProps) {
  void props;
  // TODO(task-output-view): implement
  return <div data-testid="task-log-view" />;
}

export type TaskLogViewProps = UseTaskLogArgs;

/** A task's log, read and followed through `TaskService`. */
export function TaskLogView(props: TaskLogViewProps) {
  const log = useTaskLog(props);
  return (
    <TaskLogLines
      lines={log.lines}
      hasEarlier={log.hasEarlier}
      onLoadEarlier={() => void log.loadEarlier()}
      status={log.status}
      exitCode={log.exitCode}
      errorMessage={log.errorMessage}
      following={log.following}
      onFollowingChange={log.setFollowing}
      error={log.error}
    />
  );
}
