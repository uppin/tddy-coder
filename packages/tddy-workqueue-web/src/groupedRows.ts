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
 */
export function groupedRows(ordered: WorkItem[]): GroupedRows {
  void ordered;
  // TODO(group-rows): implement
  throw new Error("groupedRows is not implemented (#pr-groups 2/5)");
}
