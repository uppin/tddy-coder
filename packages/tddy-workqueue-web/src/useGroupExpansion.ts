import { useCallback, useState } from "react";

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

function readExpandedGroupIds(queueId: string): ReadonlySet<string> {
  try {
    const raw = window.localStorage.getItem(groupExpansionStorageKey(queueId));
    if (!raw) return new Set<string>();
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return new Set<string>();
    return new Set(parsed.filter((id): id is string => typeof id === "string"));
  } catch {
    // A blocked or unreadable store only forgets the viewer's expansion; collapsed is the default.
    return new Set<string>();
  }
}

function writeExpandedGroupIds(queueId: string, groupIds: ReadonlySet<string>): void {
  try {
    window.localStorage.setItem(groupExpansionStorageKey(queueId), JSON.stringify([...groupIds]));
  } catch {
    // A blocked store only forgets; the expansion still works for this visit.
  }
}

export function useGroupExpansion(queueId: string): GroupExpansion {
  const [expandedGroupIds, setExpandedGroupIds] = useState<ReadonlySet<string>>(() =>
    readExpandedGroupIds(queueId),
  );

  const toggle = useCallback(
    (groupId: string) => {
      setExpandedGroupIds((prev) => {
        const next = new Set(prev);
        if (next.has(groupId)) {
          next.delete(groupId);
        } else {
          next.add(groupId);
        }
        writeExpandedGroupIds(queueId, next);
        return next;
      });
    },
    [queueId],
  );

  const isExpanded = useCallback(
    (groupId: string) => expandedGroupIds.has(groupId),
    [expandedGroupIds],
  );

  return { isExpanded, toggle, expandedGroupIds };
}
