/**
 * Deals changed targets to shards, the jobs `Test changed Rust code` and `Lint changed Rust code` consist of.
 *
 *   bun scripts/bazel-changed-shards.ts --targets <file> --of <n> --output <name>
 *
 * `<file>` is a list `scripts/bazel-affected.ts --changed-out` writes, one label a line. It prints
 * `<name>=["1of6","3of6",…]` for $GITHUB_OUTPUT: only the shards that have a target, or the first one alone when
 * there is no target at all, because a matrix cannot be empty.
 *
 * The shard of a target follows from its label alone. So it is the same in every run, whatever else changed, and a
 * shard finds the results of its own targets in the cache entry it saved before.
 */
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { parseArgs } from "node:util";

/** The shard of `label`, from 1 to `of`. */
export const shardOf = (label: string, of: number): number => (createHash("sha256").update(label).digest().readUInt32BE(0) % of) + 1;

/** The targets of the shard `name`, such as `3of6`. */
export function targetsOfShard(targets: readonly string[], name: string): string[] {
  const [, shard, of] = (/^([1-9]\d*)of([1-9]\d*)$/.exec(name) ?? []).map(Number);
  if (!shard || shard > of) throw new Error(`bazel-changed-shards: '${name}' is no shard, such as 3of6`);
  return targets.filter((label) => shardOf(label, of) === shard);
}

/** The names of the shards to start for `targets`. */
export function shardsFor(targets: readonly string[], of: number): string[] {
  const used = [...new Set(targets.map((label) => shardOf(label, of)))].sort((a, b) => a - b);
  return (used.length > 0 ? used : [1]).map((shard) => `${shard}of${of}`);
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { targets: { type: "string" }, of: { type: "string" }, output: { type: "string" } } });
  if (!values.targets || !values.output || !/^[1-9]\d*$/.test(values.of ?? "")) {
    console.error("usage: bun scripts/bazel-changed-shards.ts --targets <file> --of <n> --output <name>");
    process.exit(2);
  }
  const targets = readFileSync(values.targets, "utf8").split("\n").filter(Boolean);
  const shards = shardsFor(targets, Number(values.of));
  console.error(`bazel-changed-shards: ${values.output}: ${shards.map((name) => `${name}: ${targetsOfShard(targets, name).length}`).join(", ")} target(s)`);
  console.log(`${values.output}=${JSON.stringify(shards)}`);
}
