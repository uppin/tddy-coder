/**
 * Splits a Bazel acceptance selection (`scripts/bazel-affected.ts` writes it) into the lists the shards of
 * the `Bazel` check build and test.
 *
 *   bun scripts/bazel-shards.ts --selection affected.txt --shard 2 --of 4 --out shard.txt
 *
 * A package's lines stay together, because its targets share most of what they compile. Packages are
 * weighed by the tests they run and dealt heaviest first to the lightest shard, ties by name, so one
 * selection always splits the same way.
 */

/** One shard's acceptance list, as lines. It may be empty: an empty shard has nothing to do. */
export type Shard = string[];

/** `lines` (`<directive> … <label>`) in `count` shards. */
export function splitIntoShards(lines: string[], count: number): Shard[] {
  // TODO(bazel-test-shards): implement
  throw new Error(`splitIntoShards is not implemented (${lines.length} lines, ${count} shards)`);
}
