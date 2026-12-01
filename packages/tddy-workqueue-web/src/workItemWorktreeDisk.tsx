/**
 * A queue row's latest cached worktree size and the free space of the filesystem holding that
 * worktree (`#n26`). Fed per item id, like {@link WorkItemCommitCounts}; an item with no
 * cached measurement shows nothing.
 *
 * Free space below {@link LOW_FREE_SPACE_BYTES} is low: the row marks it so the operator sees
 * before starting another session on the same disk. Unknown free space (0) is never low and is
 * simply omitted — the row says nothing it does not know.
 *
 * Test id: `work-item-worktree-disk-<item id>` (`data-disk-bytes`, `data-free-bytes`, `data-low`).
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md
 */

import { createContext, useContext, useEffect, useState } from "react";
import type { Client } from "@connectrpc/connect";
import { WorktreeSizeStatus, type WorktreeService, type WorktreeStatsEvent } from "tddy-client-web/gen/worktree_pb";
import { formatDiskBytes, LOW_FREE_SPACE_BYTES } from "tddy-workspace-web";

export { LOW_FREE_SPACE_BYTES };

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

/** The latest cached measurement per worktree path, keyed the stream's rows are. *//** The latest cached measurement per worktree path, keyed the stream's rows are. */
export type WorktreeDiskByPath = ReadonlyMap<string, ItemWorktreeDisk>;

function diskOfCached(row: WorktreeStatsEvent["snapshot"][number]): ItemWorktreeDisk {
  return {
    diskBytes: row.diskBytes,
    filesystemFreeBytes: row.filesystemFreeBytes,
    filesystemTotalBytes: row.filesystemTotalBytes,
    calculatedAtUnixMs: Number(row.sizeCalculatedAtUnixMs),
  };
}

function foldDiskRow(rows: Map<string, ItemWorktreeDisk>, event: WorktreeStatsEvent): Map<string, ItemWorktreeDisk> {
  const next = new Map(rows);
  if (event.updated) {
    if (event.updated.sizeStatus === WorktreeSizeStatus.CACHED) {
      next.set(event.updated.path, diskOfCached(event.updated));
    }
    return next;
  }
  // A snapshot frame replaces the whole set: only what is cached right now.
  return new Map(
    event.snapshot
      .filter((row) => row.sizeStatus === WorktreeSizeStatus.CACHED)
      .map((row) => [row.path, diskOfCached(row)]),
  );
}

/**
 * The project's latest cached worktree measurements, from `StreamWorktreeStats` — the stream the
 * Worktrees screen and the session's Worktree tab read, so every view quotes one measurement.
 * A stream that fails, or a client that is absent, leaves the last-known rows in place rather
 * than emptying the rows the operator is reading.
 */
export function useWorkQueueWorktreeDisk(
  worktreeClient: Client<typeof WorktreeService> | undefined,
  sessionToken: string | undefined,
  projectId: string,
  refreshKey: string,
): WorktreeDiskByPath {
  const [rows, setRows] = useState<WorktreeDiskByPath>(new Map());
  useEffect(() => {
    if (!worktreeClient) return;
    let current = true;
    (async () => {
      try {
        for await (const event of worktreeClient.streamWorktreeStats({
          sessionToken,
          projectId,
          recalculateAll: false,
        })) {
          if (!current) return;
          setRows((prev) => foldDiskRow(prev instanceof Map ? prev : new Map(prev), event));
        }
      } catch {
        // A stream aborted on unmount/re-subscribe surfaces as an AbortError; any other failure
        // keeps the last-known rows (no fallback fabrication).
      }
    })();
    return () => {
      current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [worktreeClient, sessionToken, projectId, refreshKey]);
  return rows;
}

export function WorkItemWorktreeDisk({ itemId }: { itemId: string }) {
  const disk = useContext(WorkItemWorktreeDiskContext).get(itemId);
  if (!disk) return null;
  const known = disk.filesystemFreeBytes > 0n;
  const low = known && disk.filesystemFreeBytes < LOW_FREE_SPACE_BYTES;
  return (
    <span
      data-testid={`work-item-worktree-disk-${itemId}`}
      data-disk-bytes={String(disk.diskBytes)}
      data-free-bytes={known ? String(disk.filesystemFreeBytes) : undefined}
      data-low={low || undefined}
      title={`${formatDiskBytes(disk.diskBytes)} on disk${
        known
          ? `, ${formatDiskBytes(disk.filesystemFreeBytes)} of ${formatDiskBytes(disk.filesystemTotalBytes)} free${low ? " — low" : ""}`
          : ""
      }`}
      className={`flex-shrink-0 text-xs tabular-nums ${low ? "text-amber-600 dark:text-amber-400" : "text-muted-foreground"}`}
    >
      {formatDiskBytes(disk.diskBytes)}
      {known ? ` · ${formatDiskBytes(disk.filesystemFreeBytes)} free` : ""}
      {low ? " ⚠ low" : ""}
    </span>
  );
}
