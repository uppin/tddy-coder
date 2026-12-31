/**
 * A task's leading icon: its shape says where the task stands (planned, a branch, a draft or open
 * PR, ready to merge, merged, done, closed, blocked, on hold), and its colour says what its session
 * is doing — the drawer's activity colours: green while connected, green and pulsing while working,
 * yellow when it needs input, grey when disconnected, muted when there is no session to read.
 */

import type React from "react";
import {
  Ban,
  CircleCheck,
  CircleDashed,
  CirclePause,
  GitBranch,
  GitMerge,
  GitPullRequest,
  GitPullRequestArrow,
  GitPullRequestClosed,
  GitPullRequestDraft,
  Unplug,
  type LucideIcon,
} from "lucide-react";
import type { WorkItem } from "./workQueue";

/**
 * What a session is doing, in the drawer's words (`tddy-session-web`'s `SessionIndicator`; this
 * package cannot import it, so the host hands the value in).
 */
export type SessionActivity = "disconnected" | "connected" | "working" | "needs-input" | "unreachable" | "was-live";

/** Where a task stands, as its icon shows it. */
export type TaskStatusView =
  | "planned"
  | "branch"
  | "pr-draft"
  | "pr-open"
  | "ready"
  | "merged"
  | "done"
  | "closed"
  | "blocked"
  | "on-hold";

/**
 * The task's standing: an explicit status the queue records wins, then what its PR says, then
 * whether it has a branch at all.
 */
export function taskStatusOf(node: Pick<WorkItem, "internalStatus" | "branch">, prState: string | undefined): TaskStatusView {
  switch (node.internalStatus?.kind) {
    case "done":
      return "done";
    case "merged":
      return "merged";
    case "closed":
      return "closed";
    case "blocked":
      return "blocked";
    case "on-hold":
      return "on-hold";
    case "ready-to-merge":
      return "ready";
  }
  switch (prState) {
    case "merged":
      return "merged";
    case "closed":
      return "closed";
    case "draft":
      return "pr-draft";
    case "open":
      return "pr-open";
  }
  return node.branch ? "branch" : "planned";
}

const STATUS_ICON: Record<TaskStatusView, LucideIcon> = {
  planned: CircleDashed,
  branch: GitBranch,
  "pr-draft": GitPullRequestDraft,
  "pr-open": GitPullRequest,
  ready: GitPullRequestArrow,
  merged: GitMerge,
  done: CircleCheck,
  closed: GitPullRequestClosed,
  blocked: Ban,
  "on-hold": CirclePause,
};

export const TASK_STATUS_LABEL: Record<TaskStatusView, string> = {
  planned: "planned",
  branch: "in progress",
  "pr-draft": "draft PR",
  "pr-open": "PR open",
  ready: "ready to merge",
  merged: "merged",
  done: "done",
  closed: "closed",
  blocked: "blocked",
  "on-hold": "on hold",
};

/** The drawer's activity colours, as text colour (the icon is stroked, not filled). */
export const SESSION_ACTIVITY_TEXT_COLOR: Record<SessionActivity, string> = {
  connected: "text-green-500",
  working: "text-green-500",
  disconnected: "text-gray-400",
  "needs-input": "text-yellow-500",
  unreachable: "text-muted-foreground",
  "was-live": "text-green-500/60",
};

const ACTIVITY_LABEL: Record<SessionActivity, string> = {
  connected: "session idle",
  working: "session working",
  disconnected: "session disconnected",
  "needs-input": "session needs input",
  unreachable: "connection lost — the agent may still run",
  "was-live": "was running",
};

export function WorkItemStatusIcon({
  status,
  activity,
  testId,
}: {
  status: TaskStatusView;
  /** `null`: no session the queue can read. */
  activity: SessionActivity | null;
  testId?: string;
}): React.ReactElement {
  const Icon = activity === "unreachable" ? Unplug : STATUS_ICON[status];
  // Named by `aria-label` only: a `<title>` child would join the chip's own text, which states the
  // session's phase.
  const label = `${TASK_STATUS_LABEL[status]}${activity ? ` — ${ACTIVITY_LABEL[activity]}` : ""}`;
  return (
    <Icon
      data-testid={testId}
      data-status={status}
      data-activity={activity ?? "none"}
      aria-label={label}
      className={`h-4 w-4 ${activity ? SESSION_ACTIVITY_TEXT_COLOR[activity] : "text-muted-foreground"} ${
        activity === "working" ? "animate-pulse" : ""
      }`}
      strokeWidth={2.25}
    />
  );
}

/** A session's activity as a plain dot — where there is no task status to shape it (a group's session). */
export function SessionActivityDot({ activity }: { activity: SessionActivity | null }): React.ReactElement {
  const fill: Record<SessionActivity, string> = {
    connected: "bg-green-500",
    working: "bg-green-500 animate-pulse",
    disconnected: "bg-gray-400",
    "needs-input": "bg-yellow-500",
    unreachable: "bg-muted-foreground",
    "was-live": "border-2 border-green-500",
  };
  return (
    <span
      data-activity={activity ?? "none"}
      aria-label={activity ? ACTIVITY_LABEL[activity] : "no session"}
      className={`h-3 w-3 rounded-full ${activity ? fill[activity] : "bg-muted"}`}
    />
  );
}
