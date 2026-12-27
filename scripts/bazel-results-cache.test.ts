import { afterEach, describe, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serveResults } from "./bazel-results-cache";

/** `scripts/bazel-results-cache.ts` keeps what a Bazel run compiled in a directory. */

const HASH = "a".repeat(64);
const servers: ReturnType<typeof serveResults>[] = [];
afterEach(() => servers.splice(0).forEach((server) => server.stop(true)));

const aCache = (dir = mkdtempSync(join(tmpdir(), "results-"))) => {
  const server = serveResults(dir, 0);
  servers.push(server);
  const at = (path: string) => new URL(path, server.url);
  return { dir, get: (path: string) => fetch(at(path)), put: (path: string, body: string) => fetch(at(path), { method: "PUT", body }), dropUnused: () => fetch(at("/unused"), { method: "DELETE" }) };
};

describe("the results cache", () => {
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

  test("drops what this run neither read nor stored, and keeps everything else in the directory", async () => {
    // Given: an earlier run left three entries, and this one reads the first and stores a fourth
    const [READ, UNUSED, STORED] = ["b", "c", "d"].map((digit) => digit.repeat(64));
    const earlier = aCache();
    await earlier.put(`/ac/${READ}`, "a result");
    await earlier.put(`/cas/${READ}`, "its file");
    await earlier.put(`/cas/${UNUSED}`, "a file of code that is gone");
    writeFileSync(join(earlier.dir, "note.txt"), "not an entry");
    const cache = aCache(earlier.dir);
    await cache.get(`/ac/${READ}`);
    await cache.get(`/cas/${READ}`);
    await cache.put(`/cas/${STORED}`, "a new file");

    // When
    const answer = await cache.dropUnused();

    // Then
    expect(await answer.text()).toBe("dropped 1, kept 3\n");
    expect(readdirSync(join(earlier.dir, "ac"))).toEqual([READ]);
    expect(readdirSync(join(earlier.dir, "cas")).sort()).toEqual([READ, STORED]);
    expect(readdirSync(earlier.dir)).toContain("note.txt");
  });
});
