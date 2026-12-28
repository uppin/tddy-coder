import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { shardOf, shardsFor, targetsOfShard } from "./bazel-changed-shards";

/** `scripts/bazel-changed-shards.ts` deals the changed targets to the jobs that lint them, and the tests to those that run them. */

const manyTests = (count: number, crate = "core") => Array.from({ length: count }, (_, i) => `//packages/${crate}:test-${i}`);
const ALL = ["1of6", "2of6", "3of6", "4of6", "5of6", "6of6"];

describe("the shards", () => {
  test("every test is in exactly one", () => {
    // Given
    const tests = manyTests(200);

    // Then
    expect(ALL.flatMap((name) => targetsOfShard(tests, name)).sort()).toEqual([...tests].sort());
  });

  test("a test keeps its shard when the list grows, shrinks or is in another order", () => {
    // Given
    const before = manyTests(40);
    const after = [...manyTests(30, "daemon"), ...before.toReversed().slice(5)];

    // Then
    for (const name of ALL) {
      const kept = targetsOfShard(before, name).filter((label) => after.includes(label));
      expect(targetsOfShard(after, name)).toEqual(expect.arrayContaining(kept));
    }
  });

  test("the shard of a label never changes, or every cache entry saved before misses", () => {
    expect(["//packages/tddy-rpc:test-client_engine", "//packages/tddy-core:tddy-core-unit"].map((label) => shardOf(label, 6))).toEqual([1, 5]);
  });

  test("the tests of one crate are spread, since most changes touch few crates", () => {
    // When
    const sizes = ALL.map((name) => targetsOfShard(manyTests(600), name).length);

    // Then: 100 each if it were exact
    expect(Math.min(...sizes)).toBeGreaterThan(70);
    expect(Math.max(...sizes)).toBeLessThan(130);
  });

  test("only shards with a test start, and one when there is no test", () => {
    // Given
    const [one] = manyTests(1);

    // Then
    expect(shardsFor([one], 6)).toEqual([`${shardOf(one, 6)}of6`]);
    expect(shardsFor(manyTests(200), 6)).toEqual(ALL);
    expect(shardsFor([], 6)).toEqual(["1of6"]);
  });

  test.each(["0of6", "7of6", "3", "3/6", ""])("'%s' is no shard", (name) => {
    expect(() => targetsOfShard([], name)).toThrow("is no shard");
  });

  test("the CLI prints them as the output the matrix reads, under the name it is given", () => {
    // Given
    const file = join(mkdtempSync(join(tmpdir(), "shards-")), "tests.txt");
    writeFileSync(file, manyTests(200).map((label) => `${label}\n`).join(""));

    // When
    const { status, stdout } = spawnSync(process.execPath, [join(import.meta.dir, "bazel-changed-shards.ts"), "--targets", file, "--of", "6", "--output", "lint-shards"], { encoding: "utf8" });

    // Then
    expect(status).toBe(0);
    expect(stdout).toBe(`lint-shards=${JSON.stringify(ALL)}\n`);
  });
});
