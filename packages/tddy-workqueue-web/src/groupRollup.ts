import type { GroupRollupView } from "tddy-client-web/gen/work_queue_pb";

/** A group's phase, as `GroupRollupView.phase` names it (`#pr-groups` 1/5). */
export type GroupPhase = "empty" | "planned" | "open" | "merged" | "closed";

/** Why a member needs action, as `GroupAttentionView.reason` names it. */
export type GroupAttentionReason = "conflicts" | "needs-repoint" | "blocked" | "checks-failed";

/** What the group row renders of a group's roll-up (`#pr-groups` 2/5). */
export interface GroupRollupViewModel {
  phase: GroupPhase;
  memberCount: number;
  merged: number;
  open: number;
  planned: number;
  closed: number;
  checks: { running: number; failed: number; succeeded: number };
  /** In member order; one entry per member and reason. */
  attention: { itemId: string; reason: GroupAttentionReason }[];
}

/** The row's view model of the stream's `GroupRollupView`. */
export function groupRollupView(view: GroupRollupView): GroupRollupViewModel {
  return {
    phase: view.phase as GroupPhase,
    memberCount: view.memberCount,
    merged: view.merged,
    open: view.open,
    planned: view.planned,
    closed: view.closed,
    checks: {
      running: view.checksRunning,
      failed: view.checksFailed,
      succeeded: view.checksSucceeded,
    },
    attention: view.attention.map((entry) => ({
      itemId: entry.itemId,
      reason: entry.reason as GroupAttentionReason,
    })),
  };
}
