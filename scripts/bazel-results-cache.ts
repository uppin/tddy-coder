#!/usr/bin/env bun
/**
 * A Bazel HTTP cache in one directory: how a CI job starts from what earlier runs did, and hands what it did itself
 * to the jobs and the runs after it.
 *
 *   bun scripts/bazel-results-cache.ts --dir <directory> --port <port> [--from <directory>] [--read <directory>]…
 *     [--tests --run <id>]
 *
 * `--from` and `--read` are further directories, which are only read. What Bazel takes from `--from` is added to
 * `--dir`, so `--dir` ends up with what it held, what this run did, and what this run used of the other one. What it
 * takes from `--read`, which may be given more than once, is not added: a pull request reads master's entry that way,
 * so that its own holds only what master's does not.
 *
 * `--tests` is for the job that runs the tests:
 * - Files over 4 MB are not kept: they are the programs of the tests, about 73 GB. Their digests are, and with those
 *   Bazel finds the result of a test without its program. It links a program again when the test has to run.
 * - A test that passes with exactly the inputs it failed with in an earlier run is flaky. Its result is never kept, so
 *   it runs each time, and the answer to `/finish` is an error that names it, that run and this one (`--run`).
 *
 * `POST /finish?above=<bytes>` drops the entries used longest ago until no more than that many bytes are left. Its
 * body is the labels of the tests that failed, one a line, which are remembered for later runs. A test that only did
 * not finish, because the run was cancelled or Bazel crashed, has not failed and is not in it.
 *
 * Not a `--disk_cache`: Bazel always writes to one, so the job that runs the tests would keep a second copy of every
 * test program.
 */
import { existsSync, linkSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

/** `/ac/<sha256>` is the result of an action, `/cas/<sha256>` a file. */
const ENTRY = /^\/(ac|cas)\/([0-9a-f]{64})$/;
const KINDS = ["ac", "cas"];

/** Drop the entries of `dir` used longest ago, until at most `above` bytes are left. */
function dropOldest(dir: string, above: number): string {
  const entries = KINDS.flatMap((kind) => readdirSync(join(dir, kind)).map((name) => join(dir, kind, name)))
    .map((path) => ({ path, ...(({ size, mtimeMs }) => ({ size, mtimeMs }))(statSync(path)) }))
    .sort((a, b) => a.mtimeMs - b.mtimeMs);
  let left = entries.reduce((sum, { size }) => sum + size, 0);
  let dropped = 0;
  for (const { path, size } of entries) {
    if (left <= above) break;
    rmSync(path);
    left -= size;
    dropped++;
  }
  return `dropped ${dropped}, kept ${entries.length - dropped}: ${left} bytes\n`;
}

/** Larger than any log of a passing test, smaller than nearly every program. */
const PROGRAM_BYTES = 4_000_000;

export type Options = { from?: string; read?: string[]; tests?: boolean; run?: string };

/**
 * A run in which tests failed: their labels, and the actions it did not finish, by the hash of all their inputs. Bazel
 * does not say which action is which test, so a test failed with the inputs of an action if the run has both.
 */
type FailedRun = { run: string; tests: string[]; actions: string[] };

const FAILED_RUNS = "failed-runs.jsonl";

const failedRunsOf = (dir: string): FailedRun[] => {
  const file = join(dir, FAILED_RUNS);
  return existsSync(file) ? readFileSync(file, "utf8").split("\n").filter(Boolean).map((line) => JSON.parse(line)) : [];
};

export function serveResults(dir: string, port: number, { from, read = [], tests = false, run = "?" }: Options = {}): ReturnType<typeof Bun.serve> {
  for (const kind of KINDS) mkdirSync(join(dir, kind), { recursive: true });
  const ownFailedRuns = failedRunsOf(dir);
  const failedRuns = [...(from ? failedRunsOf(from) : []), ...ownFailedRuns];
  /** The last run in which the test whose files are in `testlogs/<path>` failed as the action `hash`. */
  const failedIn = (path: string, hash: string) =>
    failedRuns.findLast(({ tests, actions }) => actions.includes(hash) && tests.some((label) => `${path}/`.startsWith(`${label.slice(2).replace(":", "/")}/`)))?.run;
  /** Actions Bazel asked for in vain and has not stored since: at the end of a run, what failed or did not finish. */
  const unfinished = new Set<string>();
  const notKept = new Set<string>();
  /** The flaky tests of this run, each with the run it failed in. */
  const flaky = new Map<string, string>();
  let writes = 0;

  /** Where an entry is, taken over into `dir` if only `from` has it. */
  const found = (kind: string, hash: string): string | undefined => {
    const path = join(dir, kind, hash);
    if (!existsSync(path)) {
      const other = from && join(from, kind, hash);
      if (!other || !existsSync(other)) {
        return read.map((one) => join(one, kind, hash)).find((one) => existsSync(one));
      }
      linkSync(other, path);
    }
    // The time of the last use, which the saved cache keeps.
    const now = new Date();
    utimesSync(path, now, now);
    return path;
  };

  const store = async (kind: string, hash: string, request: Request): Promise<void> => {
    if (tests && kind === "cas" && Number(request.headers.get("content-length")) > PROGRAM_BYTES) {
      for await (const _ of request.body ?? []); // read to the end, or Bazel sees a broken connection
      notKept.add(hash);
      return;
    }
    const body = Buffer.from(await request.arrayBuffer());
    if (kind === "ac") {
      unfinished.delete(hash);
      // A result names its files by path and digest. That of a test run has the directory test.outputs,
      // and its log by the digest alone. Bazel writes its test.xml in a step of its own.
      const result = body.toString("latin1");
      const test = /\/testlogs\/([^\0-\x1f]+)\/test\.(?:outputs|xml)/.exec(result)?.[1];
      const failed = test && failedIn(test, hash);
      if (failed) {
        flaky.set(test, failed);
        return;
      }
      if (test && (result.match(/[0-9a-f]{64}/g) ?? []).some((file) => notKept.has(file))) return;
    }
    // Renamed into place, so that no reader sees half a file.
    const path = join(dir, kind, hash);
    const partial = `${path}.${writes++}.partial`;
    await Bun.write(partial, body);
    renameSync(partial, path);
  };

  return Bun.serve({
    hostname: "127.0.0.1",
    port,
    idleTimeout: 255,
    maxRequestBodySize: 4 * 1024 ** 3,
    async fetch(request) {
      const { pathname, searchParams } = new URL(request.url);
      if (request.method === "POST" && pathname === "/finish") {
        const above = searchParams.get("above") ?? "";
        if (!/^\d+$/.test(above)) return new Response("above=<bytes> is missing", { status: 400 });
        const failed = (await request.text()).split("\n").filter(Boolean);
        const all = [...ownFailedRuns, ...(failed.length > 0 ? [{ run, tests: failed, actions: [...unfinished] }] : [])];
        writeFileSync(join(dir, FAILED_RUNS), all.map((one) => `${JSON.stringify(one)}\n`).join(""));
        const errors = [...flaky].map(([test, before]) => `::error::flaky: ${test} failed in run ${before} and passed in run ${run}, with the same inputs. Fix its race: it stays red until its inputs change.\n`);
        return new Response(errors.join("") + dropOldest(dir, Number(above)), { status: flaky.size > 0 ? 409 : 200 });
      }
      const [, kind, hash] = ENTRY.exec(pathname) ?? [];
      if (!kind) return new Response("not a cache entry", { status: 400 });
      if (request.method === "PUT") {
        await store(kind, hash, request);
        return new Response(null, { status: 204 });
      }
      const path = found(kind, hash);
      if (path) return new Response(Bun.file(path));
      if (kind === "ac") unfinished.add(hash);
      return new Response(null, { status: 404 });
    },
  });
}

if (import.meta.main) {
  const string = { type: "string" } as const;
  const { values } = parseArgs({ options: { dir: string, port: string, from: string, read: { ...string, multiple: true }, run: string, tests: { type: "boolean" } } });
  const { dir, port, from, read, tests, run } = values;
  if (!dir || !/^\d+$/.test(port ?? "") || Boolean(tests) !== Boolean(run)) {
    console.error("usage: bazel-results-cache.ts --dir <directory> --port <port> [--from <directory>] [--read <directory>]… [--tests --run <id>]");
    process.exit(2);
  }
  const server = serveResults(resolve(dir), Number(port), { from: from && resolve(from), read: read?.map((one) => resolve(one)), tests, run });
  console.log(`bazel-results-cache: ${resolve(dir)} at ${server.url}`);
}
