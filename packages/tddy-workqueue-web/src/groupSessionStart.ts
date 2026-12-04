import type { CreateSessionInitialValues } from "tddy-session-create-web";
import type { WorkItem } from "./workQueue";
import type { WorkQueueAddress } from "./WorkQueueView";

/** Phases at which a member's PR needs no more work from a session. */
const SETTLED_PHASES = new Set(["merged", "closed"]);

/** The group's members, in group order — each stack bottom first, then the free ones. */
function groupMembers(group: WorkItem, nodes: WorkItem[]): WorkItem[] {
  const byId = new Map(nodes.map((node) => [node.itemId, node]));
  const memberIds = [
    ...(group.group?.stacks ?? []).flatMap((stack) => stack.members),
    ...(group.group?.free ?? []),
  ];
  return memberIds
    .map((itemId) => byId.get(itemId))
    .filter((member): member is WorkItem => member !== undefined);
}

/** A member a group session could still open on: its PR has not settled and it owns a branch. */
function workable(member: WorkItem): boolean {
  return !SETTLED_PHASES.has(member.prStatus?.phase ?? "") && Boolean(member.branch);
}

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
  if (group.sessionId && liveSessionIds.has(group.sessionId)) {
    return `group session ${group.sessionId} is running`;
  }
  if (groupMembers(group, nodes).every((member) => !workable(member))) {
    return `every PR in ${group.title} is merged or has no branch yet — nothing left to start a session on`;
  }
  return null;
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
  const member = groupMembers(group, nodes).find(workable);
  return {
    projectId: address.projectId,
    daemonInstanceId: address.daemonInstanceId,
    workQueueParent,
    workItemId: group.itemId,
    branchIntent: "work_on_selected_branch",
    selectedBranch: member?.branch ?? "",
    newBranchName: "",
    createRemoteBranch: true,
    initialPrompt: [group.title, group.description].filter(Boolean).join("\n\n"),
  };
}
