import type { CreateSessionInitialValues } from "tddy-session-create-web";
import type { WorkItem } from "./workQueue";
import type { WorkQueueAddress } from "./WorkQueueView";

/**
 * `#pr-groups` 5/5: why the group row's Start group session is disabled, or `null` when it may be
 * pressed — a live group session, or no member left to work on (every one merged, or none with a
 * branch yet). Mirrors `work_group_spawn_session`'s refusals.
 */
export function startGroupSessionBlocker(
  group: WorkItem,
  nodes: WorkItem[],
  liveSessionIds: ReadonlySet<string>,
): string | null {
  void group;
  void nodes;
  void liveSessionIds;
  // TODO(group-session): implement
  throw new Error("startGroupSessionBlocker is not implemented (#pr-groups 5/5)");
}

/**
 * What the Start-session dialog opens pre-filled with for `group`: its first unmerged member's
 * branch, "work on selected branch", the group item as the session's work item, and the group's
 * title and description as the first prompt.
 */
export function groupSessionInitialValues(
  group: WorkItem,
  nodes: WorkItem[],
  { address, workQueueParent }: { address: WorkQueueAddress; workQueueParent: string },
): CreateSessionInitialValues {
  void group;
  void nodes;
  void address;
  void workQueueParent;
  // TODO(group-session): implement
  throw new Error("groupSessionInitialValues is not implemented (#pr-groups 5/5)");
}
