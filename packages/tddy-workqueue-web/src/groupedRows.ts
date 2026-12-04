import type { WorkItem } from "./workQueue";

/** One section of an expanded group: a stack (bottom first) or the free members. */
export type GroupSection =
  | { kind: "stack"; number: number | null; members: WorkItem[] }
  | { kind: "free"; members: WorkItem[] };

/** The list's rows once groups are folded (`#pr-groups` 2/5). */
export interface GroupedRows {
  /** Plain items and groups, in the order given — never a member of a group that is present. */
  top: WorkItem[];
  /** Each group's sections, in group order, by the group's id. */
  sectionsByGroupId: ReadonlyMap<string, GroupSection[]>;
}

/**
 * Fold `ordered` (the list's reading order) into top-level rows and each group's sections. A
 * member whose group is not in `ordered` stays a top-level row, so no item ever disappears.
 *
 * Membership is the group's own declaration: a node is nested only when the group present in
 * `ordered` lists it in one of its stacks or its free members. A stale `member_of` naming a
 * missing group — or a group that no longer lists the node — leaves the row at the top level
 * rather than hiding it. A group's empty stack or an empty free list renders no section.
 */
export function groupedRows(ordered: WorkItem[]): GroupedRows {
  const byId = new Map(ordered.map((node) => [node.itemId, node]));
  const memberIdsByGroupId = new Map<string, ReadonlySet<string>>();
  for (const node of ordered) {
    if (!node.group) continue;
    const members = new Set<string>();
    for (const stack of node.group.stacks) {
      for (const memberId of stack.members) members.add(memberId);
    }
    for (const memberId of node.group.free) members.add(memberId);
    memberIdsByGroupId.set(node.itemId, members);
  }

  const isNested = (node: WorkItem): boolean => {
    const groupId = node.memberOf;
    return Boolean(groupId && byId.has(groupId) && memberIdsByGroupId.get(groupId)?.has(node.itemId));
  };

  const top = ordered.filter((node) => !isNested(node));

  const sectionsByGroupId = new Map<string, GroupSection[]>();
  for (const group of ordered) {
    if (!group.group) continue;
    const sections: GroupSection[] = [];
    for (const stack of group.group.stacks) {
      const members = stack.members
        .map((memberId) => byId.get(memberId))
        .filter((member): member is WorkItem => Boolean(member));
      if (members.length === 0) continue;
      sections.push({ kind: "stack", number: stack.number, members });
    }
    const free = group.group.free
      .map((memberId) => byId.get(memberId))
      .filter((member): member is WorkItem => Boolean(member));
    if (free.length > 0) sections.push({ kind: "free", members: free });
    sectionsByGroupId.set(group.itemId, sections);
  }

  return { top, sectionsByGroupId };
}
