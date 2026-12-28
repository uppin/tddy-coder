import { afterEach, describe, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type Options, serveResults } from "./bazel-results-cache";

/** `scripts/bazel-results-cache.ts` keeps what a Bazel run compiled in a directory. */

const HASH = "a".repeat(64);
const servers: ReturnType<typeof serveResults>[] = [];
afterEach(() => servers.splice(0).forEach((server) => server.stop(true)));

const aCache = (dir = mkdtempSync(join(tmpdir(), "results-")), options: Options = {}) => {
  const server = serveResults(dir, 0, options);
  servers.push(server);
  const at = (path: string) => new URL(path, server.url);
  return { dir, get: (path: string) => fetch(at(path)), put: (path: string, body: string) => fetch(at(path), { method: "PUT", body }), finish: (above: number | string, failedTests: string[] = []) => fetch(at(`/finish?above=${above}`), { method: "POST", body: failedTests.join("\n") }) };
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
    const cache = aCache(own.dir, { from: master.dir });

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
    expect(await (await cache.finish(30)).text()).toBe("dropped 0, kept 3: 30 bytes\n");
    expect(await (await cache.finish(25)).text()).toBe("dropped 1, kept 2: 20 bytes\n");
    expect(readdirSync(join(cache.dir, "cas")).sort()).toEqual([READ, NEW]);
    expect(readdirSync(cache.dir)).toContain("note.txt");
  });

  test("asks how much to keep before it drops anything", async () => {
    expect((await aCache().finish("")).status).toBe(400);
  });

  test("answers from a directory to read, and adds nothing of it", async () => {
    // Given
    const compiled = aCache();
    await compiled.put(`/cas/${HASH}`, "a compiled crate");
    const cache = aCache(undefined, { read: [aCache().dir, compiled.dir] });

    // Then
    expect(await (await cache.get(`/cas/${HASH}`)).text()).toBe("a compiled crate");
    expect(readdirSync(join(cache.dir, "cas"))).toEqual([]);
  });
});

describe("the entry of a pull request, which is saved without what master's holds", () => {
  const [LOG, CORE, WEB, CLI] = ["b", "c", "d", "e"].map((digit) => digit.repeat(64));

  /** A run that needs `crates`, from master's entry and its own: what it had to compile. */
  const aRun = async (own: string, master: string, crates: string[]) => {
    const cache = aCache(own, { read: [master] });
    const compiled: string[] = [];
    for (const crate of crates) {
      if ((await cache.get(`/ac/${crate}`)).ok) continue;
      await cache.put(`/cas/${crate}`, "a compiled crate");
      await cache.put(`/ac/${crate}`, `its file is ${crate}`);
      compiled.push(crate);
    }
    await cache.finish(1_000_000);
    return compiled;
  };
  const anEntry = async (...crates: string[]) => {
    const { dir } = aCache();
    await aRun(dir, aCache().dir, crates);
    return dir;
  };
  const heldBy = (entry: string) => ["ac", "cas"].map((kind) => readdirSync(join(entry, kind)).sort());

  test("a second run compiles nothing the first one compiled, and the entry holds nothing of master's", async () => {
    // Given
    const [master, own] = [await anEntry(LOG, CORE), await anEntry()];

    // When
    const first = await aRun(own, master, [LOG, CORE, WEB]);
    const second = await aRun(own, master, [LOG, CORE, WEB]);

    // Then
    expect([first, second]).toEqual([[WEB], []]);
    expect(heldBy(own)).toEqual([[WEB], [WEB]]);
  });

  test("what a run compiled before it failed is there for the next, and still after that one", async () => {
    // Given: the first run stops before CLI
    const [master, own] = [await anEntry(LOG), await anEntry()];
    await aRun(own, master, [LOG, WEB]);

    // When
    const second = await aRun(own, master, [LOG, CLI]);
    const third = await aRun(own, master, [LOG, WEB, CLI]);

    // Then
    expect([second, third]).toEqual([[CLI], []]);
    expect(heldBy(own)).toEqual([[WEB, CLI], [WEB, CLI]]);
  });

  test("when master's entry has changed, the next run compiles what is gone from it, and keeps that too", async () => {
    // Given
    const own = await anEntry();
    await aRun(own, await anEntry(LOG, CORE), [LOG, CORE, WEB]);
    const changed = await anEntry(CORE);

    // When
    const runs = [await aRun(own, changed, [LOG, CORE, WEB]), await aRun(own, changed, [LOG, CORE, WEB])];

    // Then
    expect(runs).toEqual([[LOG], []]);
    expect(heldBy(own)).toEqual([[LOG, WEB], [LOG, WEB]]);
  });

  test("without any entry of master's a run compiles everything, and the next one nothing", async () => {
    // Given
    const [none, own] = [await anEntry(), await anEntry()];

    // Then
    expect(await aRun(own, none, [LOG, WEB])).toEqual([LOG, WEB]);
    expect(await aRun(own, none, [LOG, WEB])).toEqual([]);
  });
});

describe("the results cache of the job that runs the tests", () => {
  const [RUN, LOG, PROGRAM] = ["b", "c", "d"].map((digit) => digit.repeat(64));
  /** What Bazel stores for a test that passed: its directory of outputs by path and digest, and the digest of its log. */
  const aPass = (log: string) => `\n\x20bazel-out/k8-fastbuild/testlogs/packages/tddy-rpc/test-echo/test.outputs\x1a\x44\x0a\x40${"e".repeat(64)}\x10\x05\x32\x44\x0a\x40${log}`;
  const tests = (dir?: string, options: Options = {}) => aCache(dir, { tests: true, run: "1-1", ...options });
  const TEST = "//packages/tddy-rpc:test-echo";

  test("keeps a pass, and what linking gave, but not the program", async () => {
    // Given
    const cache = tests();

    // When
    await cache.put(`/cas/${PROGRAM}`, "x".repeat(4_000_001));
    await cache.put(`/ac/${PROGRAM}`, `the program is ${PROGRAM}`);
    await cache.put(`/cas/${LOG}`, "test echo ... ok");
    await cache.put(`/ac/${RUN}`, aPass(LOG));

    // Then: with the digest of the program Bazel finds the pass, and it links again only what it has to run
    expect(readdirSync(join(cache.dir, "cas"))).toEqual([LOG]);
    expect(readdirSync(join(cache.dir, "ac")).sort()).toEqual([RUN, PROGRAM]);
  });

  test("keeps no pass without its log", async () => {
    // Given
    const cache = tests();
    await cache.put(`/cas/${LOG}`, "x".repeat(4_000_001));

    // When
    await cache.put(`/ac/${RUN}`, aPass(LOG));

    // Then
    expect((await cache.get(`/ac/${RUN}`)).status).toBe(404);
  });

  /** The run `run`, in which Bazel looks for the test's result, and stores one only if the test passes. */
  const aRun = async (run: string, dir: string | undefined, { passes, failed = passes ? [] : [TEST], from }: { passes: boolean; failed?: string[]; from?: string }) => {
    const cache = tests(dir, { run, from });
    const found = (await cache.get(`/ac/${RUN}`)).status === 200;
    if (!found && passes) {
      await cache.put(`/cas/${LOG}`, "test echo ... ok");
      await cache.put(`/ac/${RUN}`, aPass(LOG));
    }
    const answer = await cache.finish(1_000_000, failed);
    return { dir: cache.dir, found, ok: answer.ok, said: await answer.text() };
  };

  test("a test that passes with the inputs it failed with is an error that names it and both runs, each time", async () => {
    // Given
    const { dir, ok } = await aRun("100-1", undefined, { passes: false });

    // When
    const runs = [await aRun("200-1", dir, { passes: true }), await aRun("300-1", dir, { passes: true })];

    // Then
    expect(ok).toBe(true);
    expect(runs.map((run) => [run.found, run.ok])).toEqual([[false, false], [false, false]]);
    expect(runs[0].said).toContain("::error::flaky: packages/tddy-rpc/test-echo failed in run 100-1 and passed in run 200-1, with the same inputs.");
    expect(runs[1].said).toContain("failed in run 100-1 and passed in run 300-1,");
  });

  test("the failure may be master's, which is not added to the run's own", async () => {
    // Given
    const master = await aRun("100-1", undefined, { passes: false });

    // When
    const { dir, ok, said } = await aRun("200-1", undefined, { passes: true, from: master.dir });

    // Then
    expect(ok).toBe(false);
    expect(said).toContain("failed in run 100-1 and passed in run 200-1,");
    expect((await aRun("300-1", dir, { passes: true })).ok).toBe(true);
  });

  test("a test that keeps failing is red as a failure, not as flaky", async () => {
    // Given
    const { dir } = await aRun("100-1", undefined, { passes: false });

    // Then
    expect((await aRun("200-1", dir, { passes: false })).ok).toBe(true);
  });

  test.each([
    ["a run that was cancelled, or in which Bazel crashed", []],
    ["a run in which another test failed", ["//packages/tddy-rpc:test-echo_twice", "//packages/tddy-core:test-echo"]],
  ])("a test that did not finish in %s has not failed", async (_, failed) => {
    // Given
    const { dir } = await aRun("100-1", undefined, { passes: false, failed });

    // When
    const runs = [await aRun("200-1", dir, { passes: true }), await aRun("300-1", dir, { passes: true })];

    // Then
    expect(runs.map((run) => [run.found, run.ok])).toEqual([[false, true], [true, true]]);
  });
});
