import { afterEach, describe, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serveCrateCache } from "./bazel-crate-cache";

/** `scripts/bazel-crate-cache.ts` keeps the compiled third-party crates of a Bazel run in a directory. */

const HASH = "a".repeat(64);
const servers: ReturnType<typeof serveCrateCache>[] = [];
afterEach(() => servers.splice(0).forEach((server) => server.stop(true)));

const aCache = (dir = mkdtempSync(join(tmpdir(), "crate-cache-"))) => {
  const server = serveCrateCache(dir, 0);
  servers.push(server);
  const at = (path: string) => new URL(path, server.url);
  return { dir, get: (path: string) => fetch(at(path)), put: (path: string, body: string) => fetch(at(path), { method: "PUT", body }) };
};

describe("the crate cache", () => {
  test.each(["ac", "cas"])("gives back what Bazel stored under /%s", async (kind) => {
    // Given
    const cache = aCache();

    // When
    const stored = await cache.put(`/${kind}/${HASH}`, "a compiled crate");

    // Then
    expect(stored.ok).toBe(true);
    expect(await (await cache.get(`/${kind}/${HASH}`)).text()).toBe("a compiled crate");
  });

  test("answers 404 for what it does not hold, which Bazel takes as a miss", async () => {
    // Given
    const cache = aCache();
    await cache.put(`/cas/${HASH}`, "a file");

    // Then
    expect((await cache.get(`/ac/${HASH}`)).status).toBe(404);
  });

  test("a later run on the same directory finds what an earlier one stored", async () => {
    // Given
    const { dir, put } = aCache();
    await put(`/cas/${HASH}`, "a compiled crate");

    // Then
    expect(await (await aCache(dir).get(`/cas/${HASH}`)).text()).toBe("a compiled crate");
  });

  test("leaves only whole entries in the directory", async () => {
    // Given
    const { dir, put } = aCache();

    // When
    await Promise.all(Array.from({ length: 8 }, () => put(`/cas/${HASH}`, "a compiled crate")));

    // Then
    expect(readdirSync(join(dir, "cas"))).toEqual([HASH]);
  });

  test.each(["/", "/cas/short", `/other/${HASH}`, `/cas/${HASH}/more`])("refuses %s, which is no cache entry", async (path) => {
    expect((await aCache().put(path, "x")).status).toBe(400);
  });
});

describe("our own targets", () => {
  test("every rule the macro declares keeps its results out of the cache", () => {
    // When
    const macro = readFileSync(join(import.meta.dir, "..", "bazel/rust.bzl"), "utf8");

    // Then: the rules are loaded under a private name, so only their tagged form can be used
    for (const rule of ["cargo_build_script", "rust_binary", "rust_library", "rust_test"]) {
      expect(macro).toContain(`${rule} = _own(_${rule})`);
      expect(macro).toMatch(new RegExp(`load\\(.*\\b_?${rule} = "${rule}"`));
    }
    expect(macro).toContain('_OWN = ["no-remote-cache-upload"]');
  });
});
