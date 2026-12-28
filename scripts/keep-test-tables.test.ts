import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

/** The rows of `test.each` and `describe.each` reach the tests whole (`scripts/keep-test-tables.ts`). */

const ROOT = join(import.meta.dir, "..");
const PRELOAD = join(ROOT, "scripts/keep-test-tables.ts");
const SETTINGS = ["bunfig.toml", ...readdirSync(join(ROOT, "packages")).map((name) => `packages/${name}/bunfig.toml`)].filter((path) =>
  existsSync(join(ROOT, path)),
);

describe("the tables of test.each", () => {
  test("their rows survive a garbage collection between the start of the file and the test", () => {
    // When: the engine collects after every fifth allocation instead of once in a while
    const { status, stderr } = spawnSync(process.execPath, ["test", "./scripts/fixtures/test-each-rows.fixture.ts"], {
      cwd: ROOT,
      env: { ...process.env, BUN_JSC_slowPathAllocsBetweenGCs: "5" },
      encoding: "utf8",
    });

    // Then
    expect(stderr).toContain("25 pass");
    expect(status).toBe(0);
  });

  test.each(SETTINGS)("are kept by the tests that %s sets up", (path) => {
    const preloads = (Bun.TOML.parse(readFileSync(join(ROOT, path), "utf8")) as { test: { preload?: string[] } }).test.preload ?? [];

    expect(preloads.map((file) => resolve(ROOT, dirname(path), file))).toContain(PRELOAD);
  });
});
