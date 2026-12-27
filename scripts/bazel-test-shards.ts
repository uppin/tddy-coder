/**
 * Deals the tests of a change to shards, the jobs `Test changed Rust code` consists of.
 *
 *   bun scripts/bazel-test-shards.ts --tests <file> --of <n>
 *
 * `<file>` is the list `scripts/bazel-affected.ts --changed-out` writes, one label a line. It prints
 * `shards=["1of6","3of6",…]` for $GITHUB_OUTPUT: only the shards that have a test, or the first one alone when there
 * is no test at all, because a matrix cannot be empty.
 *
 * The shard of a test follows from its label alone. So it is the same in every run, whatever else changed, and a
 * shard finds the results of its own tests in the cache entry it saved before.
 */
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { parseArgs } from "node:util";

/** The shard of `label`, from 1 to `of`. */
export const shardOf = (label: string, of: number): number => (createHash("sha256").update(label).digest().readUInt32BE(0) % of) + 1;

/** The tests of the shard `name`, such as `3of6`. */
export function testsOfShard(tests: readonly string[], name: string): string[] {
  const [, shard, of] = (/^([1-9]\d*)of([1-9]\d*)$/.exec(name) ?? []).map(Number);
  if (!shard || shard > of) throw new Error(`bazel-test-shards: '${name}' is no shard, such as 3of6`);
  return tests.filter((label) => shardOf(label, of) === shard);
}

/** The names of the shards to start for `tests`. */
export function shardsFor(tests: readonly string[], of: number): string[] {
  const used = [...new Set(tests.map((label) => shardOf(label, of)))].sort((a, b) => a - b);
  return (used.length > 0 ? used : [1]).map((shard) => `${shard}of${of}`);
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { tests: { type: "string" }, of: { type: "string" } } });
  if (!values.tests || !/^[1-9]\d*$/.test(values.of ?? "")) {
    console.error("usage: bun scripts/bazel-test-shards.ts --tests <file> --of <n>");
    process.exit(2);
  }
  const tests = readFileSync(values.tests, "utf8").split("\n").filter(Boolean);
  const shards = shardsFor(tests, Number(values.of));
  console.error(`bazel-test-shards: ${shards.map((name) => `${name}: ${testsOfShard(tests, name).length}`).join(", ")} test target(s)`);
  console.log(`shards=${JSON.stringify(shards)}`);
}
