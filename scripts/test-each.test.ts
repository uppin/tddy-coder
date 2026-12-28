import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { eachOf } from "./test-each";

/** `test.each` and `describe.each` without bun's own implementation, which loses arguments (`scripts/test-each.ts`). */

const ROOT = join(import.meta.dir, "..");

/** Declares `table` with a stand-in for `test`, runs every test, and gives their names and what each was called with. */
function declared(table: readonly unknown[], name: string, options?: unknown) {
  const tests: { name: string; body: () => unknown; options?: unknown }[] = [];
  const calls: unknown[][] = [];
  eachOf((name, body, options) => tests.push({ name, body, options }))(table)(name, (...row) => calls.push(row), options);
  for (const { body } of tests) body();
  return { names: tests.map(({ name }) => name), calls, options: tests.map(({ options }) => options) };
}

describe("a table", () => {
  test("declares one test for each row and calls it with the values of the row", () => {
    const { names, calls } = declared([["one", 1], ["two", 2]], "%s is %d");

    expect(names).toEqual(["one is 1", "two is 2"]);
    expect(calls).toEqual([["one", 1], ["two", 2]]);
  });

  test("hands on an array inside a row as one argument, the empty one too", () => {
    const { names, calls } = declared([[[]], [["a", "b"]]], "arguments %j");

    expect(names).toEqual(["arguments []", 'arguments ["a","b"]']);
    expect(calls).toEqual([[[]], [["a", "b"]]]);
  });

  test("hands on a row that is no array as the one argument, and names the test after its fields", () => {
    const deleted = { status: "D", path: "src/gone.rs" };

    expect(declared([deleted], "$status $path, not $other")).toMatchObject({ names: ["D src/gone.rs, not $other"], calls: [[deleted]] });
  });

  test("leaves a placeholder without a value, and a value without a placeholder", () => {
    expect(declared([["a", "$1 %s"]], "%s").names).toEqual(["a"]);
    expect(declared([["$1 %s"]], "%s and %s, 100%%").names).toEqual(["$1 %s and %s, 100%"]);
  });

  test("hands on the options, such as a timeout", () => {
    expect(declared([["a"]], "%s", 60_000).options).toEqual([60_000]);
  });
});

test("is what the script tests use, because the root bunfig.toml preloads it", () => {
  const { preload } = (Bun.TOML.parse(readFileSync(join(ROOT, "bunfig.toml"), "utf8")) as { test: { preload: string[] } }).test;

  expect(preload.map((file) => resolve(ROOT, file))).toContain(join(ROOT, "scripts/test-each.ts"));
  expect([describe.each, test.each].map((each) => each.toString().includes("[native code]"))).toEqual([false, false]);
});
