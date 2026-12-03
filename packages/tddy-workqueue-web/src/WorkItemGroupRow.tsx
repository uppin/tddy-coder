import type React from "react";
import type { GroupSection } from "./groupedRows";
import type { GroupRollupViewModel } from "./groupRollup";
import type { WorkItem } from "./workQueue";

/**
 * A group item's row (`#pr-groups` 2/5): collapsed, its title, roll-up phase, `merged/total`,
 * summed checks and attention marker; expanded, its sections — a sub-header per stack
 * (`stack #N`, or `stack` when unregistered) with its members bottom first, then `free PRs` —
 * each member rendered by `renderMember` as a full row.
 *
 * Test ids: `work-item-group-row-<id>`, `work-item-group-toggle-<id>`, `work-item-group-phase-<id>`
 * (`data-phase`), `work-item-group-count-<id>`, `work-item-group-checks-<id>`,
 * `work-item-group-attention-<id>` (its `title` lists each member and reason),
 * `work-item-group-section-<id>-<index>` (`data-kind` `stack` | `free`).
 */
export interface WorkItemGroupRowProps {
  group: WorkItem;
  /** Absent until the status stream has answered for the group. */
  rollup?: GroupRollupViewModel;
  sections: GroupSection[];
  expanded: boolean;
  onToggleExpanded: (groupId: string) => void;
  renderMember: (member: WorkItem) => React.ReactNode;
}

export function WorkItemGroupRow(props: WorkItemGroupRowProps): React.ReactElement | null {
  void props;
  // TODO(group-rows): implement
  return null;
}
