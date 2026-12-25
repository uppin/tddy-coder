/**
 * The Bazel CI cache's two decisions — what to drop from the disk cache before `master` saves it, and
 * which saved entries to delete afterwards (docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-ci-cache.md,
 * #bazel-rust-3 12/12).
 *
 * Only `master` writes the cache. Before a save, the disk cache is trimmed to this run's working set
 * (entries whose mtime is older than a marker written before the build were neither read nor written)
 * and refused above a size ceiling. After a save, every older `master` entry of the same os/arch prefix
 * is deleted, so one entry per prefix remains; a `bazel-` entry on any other ref is deleted too.
 *
 * CLI (.github/workflows/bazel.yml):
 *
 *   bun scripts/bazel-cache.ts prune <disk-cache-dir> --marker <file> --max-gb <n>
 *       trims, prints `save=true|false` for $GITHUB_OUTPUT and the kept size
 *   bun scripts/bazel-cache.ts retention --prefix <bazel-v1-<os>-<arch>-…->
 *       lists the repository's caches with `gh cache list` and deletes with `gh cache delete`
 */

/** One file of the disk cache. */
export type DiskEntry = { path: string; mtimeMs: number; size: number };

/** The entries this run did not touch: modified before the marker was written. */
export function entriesToPrune(entries: DiskEntry[], markerMs: number): DiskEntry[] {
  throw new Error(`not implemented: entriesToPrune(${entries.length}, ${markerMs})`);
}

export type PruneResult = { removed: number; removedBytes: number; keptBytes: number };

/** Delete, under `dir`, every file modified before `markerMs`; report what was removed and kept. */
export function pruneDiskCache(dir: string, markerMs: number): PruneResult {
  throw new Error(`not implemented: pruneDiskCache (${markerMs})`);
}

export type SizeVerdict = { save: boolean; message: string };

/** Whether a cache of `bytes` may be saved under a ceiling of `maxGb` GiB; the message names both. */
export function sizeVerdict(bytes: number, maxGb: number): SizeVerdict {
  throw new Error(`not implemented: sizeVerdict(${bytes}, ${maxGb})`);
}

/** One Actions cache entry, as `gh cache list --json id,key,ref,createdAt,sizeInBytes` reports it. */
export type CacheEntry = { id: number; key: string; ref: string; createdAt: string; sizeInBytes: number };

/**
 * The entries to delete after a `master` save: of the `master` entries whose key starts with `prefix`,
 * all but the newest `keep` (default 1); and every entry of the `family` (default `bazel-`) on a ref
 * other than `master`. Nothing outside the family is ever selected.
 */
export function cachesToDelete(caches: CacheEntry[], options: { prefix: string; family?: string; keep?: number }): CacheEntry[] {
  throw new Error(`not implemented: cachesToDelete(${caches.length}, ${options.prefix})`);
}
