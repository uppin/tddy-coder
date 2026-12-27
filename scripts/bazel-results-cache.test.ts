import { afterEach, describe, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serveResults } from "./bazel-results-cache";

/** `scripts/bazel-results-cache.ts` keeps what a Bazel run compiled in a directory. */

const HASH = "a".repeat(64);
const servers: ReturnType<typeof serveResults>[] = [];
afterEach(() => servers.splice(0).forEach((server) => server.stop(true)));

const aCache = (dir = mkdtempSync(join(tmpdir(), "results-")), from?: string) => {
  const server = serveResults(dir, 0, from);
  servers.push(server);
  const at = (path: string) => new URL(path, server.url);
  return { dir, get: (path: string) => fetch(at(path)), put: (path: string, body: string) => fetch(at(path), { method: "PUT", body }), dropOldest: (above: number | string) => fetch(at(`/oldest?above=${above}`), { method: "DELETE" }) };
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

  test("takes over what it uses of a second directory, and leaves that one as it was", async () => {
    // Given
    const [USED, UNUSED, OWN] = ["b", "c", "d"].map((digit) => digit.repeat(64));
    const master = aCache();
    for (const hash of [USED, UNUSED]) await master.put(`/cas/${hash}`, `master's ${hash[0]}`);
    const own = aCache();
    await own.put(`/cas/${OWN}`, "from a run before");
    const cache = aCache(own.dir, master.dir);

    // When
    const used = await cache.get(`/cas/${USED}`);

    // Then
    expect(await used.text()).toBe("master's b");
    expect(readdirSync(join(own.dir, "cas")).sort()).toEqual([USED, OWN]);
    expect(readdirSync(join(master.dir, "cas")).sort()).toEqual([USED, UNUSED]);
    expect((await cache.get(`/cas/${HASH}`)).status).toBe(404);
  });

  test("runs that each compiled a part leave the next one all of it", async () => {
    // Given: three runs, each from what the one before saved, and each stopped after another crate
    const crates = ["b", "c", "d"].map((digit) => digit.repeat(64));
    const { dir } = aCache();

    // When
    for (const crate of crates) await aCache(dir).put(`/cas/${crate}`, "a crate");

    // Then
    const fourth = aCache(dir);
    for (const crate of crates) expect((await fourth.get(`/cas/${crate}`)).status).toBe(200);
  });

  test("drops what was used longest ago once there is more than asked for, and nothing before that", async () => {
    // Given: three entries of 10 bytes, of which the oldest was just read again
    const [READ, OLD, NEW] = ["b", "c", "d"].map((digit) => digit.repeat(64));
    const cache = aCache();
    for (const [age, hash] of [[3, READ], [2, OLD], [1, NEW]] as const) {
      await cache.put(`/cas/${hash}`, "0123456789");
      const then = new Date(Date.now() - age * 3_600_000);
      utimesSync(join(cache.dir, "cas", hash), then, then);
    }
    writeFileSync(join(cache.dir, "note.txt"), "not an entry");
    await cache.get(`/cas/${READ}`);

    // Then
    expect(await (await cache.dropOldest(30)).text()).toBe("dropped 0, kept 3: 30 bytes\n");
    expect(await (await cache.dropOldest(25)).text()).toBe("dropped 1, kept 2: 20 bytes\n");
    expect(readdirSync(join(cache.dir, "cas")).sort()).toEqual([READ, NEW]);
    expect(readdirSync(cache.dir)).toContain("note.txt");
  });

  test("asks how much to keep before it drops anything", async () => {
    expect((await aCache().dropOldest("")).status).toBe(400);
  });
});
