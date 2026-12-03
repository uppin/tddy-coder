/**
 * Which groups of a queue the viewer has expanded (`#pr-groups` 2/5). A per-viewer convenience:
 * remembered in `localStorage` per queue (every access wrapped, so a blocked store only forgets),
 * collapsed by default.
 */
export interface GroupExpansion {
  isExpanded: (groupId: string) => boolean;
  toggle: (groupId: string) => void;
  /** The expanded group ids — what decides which members' branches are queried. */
  expandedGroupIds: ReadonlySet<string>;
}

/** The `localStorage` key the expansion of queue `queueId` is kept under. */
export function groupExpansionStorageKey(queueId: string): string {
  return `tddy.workqueue.expandedGroups.${queueId}`;
}

export function useGroupExpansion(queueId: string): GroupExpansion {
  void queueId;
  // TODO(group-rows): implement
  return { isExpanded: () => false, toggle: () => undefined, expandedGroupIds: new Set() };
}
