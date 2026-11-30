/**
 * A queue row's latest cached worktree size and the free space of the filesystem holding that
 * worktree (`#n26`). Fed per item id, like {@link WorkItemCommitCountsContext}; an item with no
 * cached measurement shows nothing.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md
 */

import { createContext } from "react";

export interface ItemWorktreeDisk {
  /** The worktree's own size, in bytes, as last calculated. */
  diskBytes: bigint;
  /** Free bytes of the filesystem holding the worktree; 0n when unknown. */
  filesystemFreeBytes: bigint;
  /** Total bytes of that filesystem; 0n when unknown. */
  filesystemTotalBytes: bigint;
  /** When the size was calculated, ms since the epoch. */
  calculatedAtUnixMs: number;
}

export const WorkItemWorktreeDiskContext = createContext<ReadonlyMap<string, ItemWorktreeDisk>>(new Map());

export function WorkItemWorktreeDisk({ itemId }: { itemId: string }) {
  void itemId;
  return null;
}
