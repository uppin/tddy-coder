// A task's line log: `TaskLogLines` renders it (stderr marked, "Load earlier", "Jump to latest",
// the end state); `TaskLogView` connects it to `useTaskLog`.
//
// Test ids: `task-log-view`, `task-log-line-<offset>` (with `data-stream`), `task-log-load-earlier`,
// `task-log-jump-latest`, `task-log-end-state`, `task-log-error`.
//
// Feature: docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md

import React, { useLayoutEffect, useRef } from "react";
import { TaskStatusProto, type TaskStatusProto as TaskStatus } from "tddy-client-web/gen/tasks_pb";
import { useTaskLog, type TaskLogLineView, type UseTaskLogArgs } from "./useTaskLog";

export interface TaskLogLinesProps {
  lines: TaskLogLineView[];
  hasEarlier: boolean;
  onLoadEarlier(): void;
  status: TaskStatus;
  exitCode?: number;
  errorMessage?: string;
  following: boolean;
  onFollowingChange(following: boolean): void;
  error?: string;
}

/** How close to the bottom the reader still counts as following. */
const FOLLOW_THRESHOLD_PX = 32;

const STREAM_CLASS: Record<TaskLogLineView["stream"], string> = {
  stdout: "text-green-400",
  stderr: "text-red-400",
  info: "text-muted-foreground",
};

/** The end state's text once the task reached a terminal status; nothing while it runs. */
function endStateText(status: TaskStatus, exitCode?: number, errorMessage?: string): string | undefined {
  switch (status) {
    case TaskStatusProto.TASK_STATUS_COMPLETED:
      return `exited ${exitCode ?? 0}`;
    case TaskStatusProto.TASK_STATUS_FAILED:
      return `failed: ${errorMessage || "the task failed"}`;
    case TaskStatusProto.TASK_STATUS_CANCELLED:
      return "cancelled";
    default:
      return undefined;
  }
}

/** The presentational log: lines, paging and follow controls, end state. */
export function TaskLogLines(props: TaskLogLinesProps) {
  const { lines, hasEarlier, onLoadEarlier, status, exitCode, errorMessage, following, onFollowingChange, error } =
    props;
  const viewRef = useRef<HTMLDivElement>(null);
  // What the previous render showed, so a page prepended above the reader moves the viewport down
  // by exactly the added height and their place in the log is kept.
  const previousRef = useRef<{ firstOffset: bigint | null; scrollHeight: number }>({
    firstOffset: null,
    scrollHeight: 0,
  });

  useLayoutEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const firstOffset = lines[0]?.offset ?? null;
    const previous = previousRef.current;
    if (following) {
      view.scrollTop = view.scrollHeight;
    } else if (
      firstOffset !== null &&
      previous.firstOffset !== null &&
      firstOffset < previous.firstOffset
    ) {
      view.scrollTop += view.scrollHeight - previous.scrollHeight;
    }
    previousRef.current = { firstOffset, scrollHeight: view.scrollHeight };
  });

  const atBottom = (view: HTMLDivElement) =>
    view.scrollHeight - view.scrollTop - view.clientHeight < FOLLOW_THRESHOLD_PX;

  const handleScroll = (event: React.UIEvent<HTMLDivElement>) => {
    // Scrolling away from the end stops the follow; the reader returns with "Jump to latest".
    if (following && !atBottom(event.currentTarget)) onFollowingChange(false);
  };

  const jumpToLatest = () => {
    const view = viewRef.current;
    if (view) view.scrollTop = view.scrollHeight;
    onFollowingChange(true);
  };

  const end = endStateText(status, exitCode, errorMessage);

  return (
    <div className="relative flex-1 min-h-0 flex flex-col">
      <div
        ref={viewRef}
        data-testid="task-log-view"
        className="flex-1 min-h-0 overflow-y-auto bg-black font-mono text-xs p-3"
        onScroll={handleScroll}
      >
        {hasEarlier && (
          <button
            data-testid="task-log-load-earlier"
            className="mb-2 px-2 py-1 text-xs rounded border border-border text-muted-foreground hover:text-foreground"
            onClick={onLoadEarlier}
          >
            Load earlier
          </button>
        )}
        {lines.map((line) => (
          <div
            key={line.offset}
            data-testid={`task-log-line-${line.offset}`}
            data-stream={line.stream}
            className={`whitespace-pre-wrap break-all ${STREAM_CLASS[line.stream]}`}
          >
            {line.text}
          </div>
        ))}
        {end && (
          <div data-testid="task-log-end-state" className="mt-2 text-muted-foreground">
            {end}
          </div>
        )}
      </div>
      {!following && (
        <button
          data-testid="task-log-jump-latest"
          className="absolute bottom-3 right-4 px-2 py-1 text-xs rounded border border-border bg-background shadow"
          onClick={jumpToLatest}
        >
          Jump to latest
        </button>
      )}
      {error && (
        <div data-testid="task-log-error" className="px-3 py-1 text-xs text-red-400">
          {error}
        </div>
      )}
    </div>
  );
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
