#!/usr/bin/env bun
/**
 * A Bazel HTTP cache in one directory: how a CI job starts from what earlier runs did, and hands what it did itself
 * to the jobs and the runs after it.
 *
 *   bun scripts/bazel-results-cache.ts --dir <directory> --port <port> [--from <directory>] [--read <directory>] [--tests]
 *
 * `--from` and `--read` are further directories, which are only read. What Bazel takes from `--from` is added to
 * `--dir`, so `--dir` ends up with what it held, what this run did, and what this run used of the other one. What it
 * takes from `--read` is not added.
 *
 * `--tests` is for the job that runs the tests:
 * - Files over 4 MB are not kept: they are the programs of the tests, about 73 GB. Their digests are, and with those
 *   Bazel finds the result of a test without its program. It links a program again when the test has to run.
 * - A test that passes with exactly the inputs it failed with before is flaky. Its result is never kept, so it runs
 *   each time, and the answer to `/finish` names it.
 *
 * `POST /finish?above=<bytes>` drops the entries used longest ago until no more than that many bytes are left. With
 * `&failures=keep` it also remembers what failed. Leave that out when the run was cancelled: what was still running
 * has not failed.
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

export type Options = { from?: string; read?: string; tests?: boolean };

export function serveResults(dir: string, port: number, { from, read, tests = false }: Options = {}): ReturnType<typeof Bun.serve> {
  for (const kind of KINDS) mkdirSync(join(dir, kind), { recursive: true });
  const failures = join(dir, "failures.txt");
  /** Actions that failed in an earlier run, by the hash of all their inputs. */
  const failedBefore = new Set(existsSync(failures) ? readFileSync(failures, "utf8").split("\n").filter(Boolean) : []);
  /** Actions Bazel asked for in vain and has not stored since: at the end of a run, the ones that failed. */
  const unfinished = new Set<string>();
  const notKept = new Set<string>();
  const flaky: string[] = [];
  let writes = 0;

  /** Where an entry is, taken over into `dir` if only `from` has it. */
  const found = (kind: string, hash: string): string | undefined => {
    const path = join(dir, kind, hash);
    if (!existsSync(path)) {
      const other = from && join(from, kind, hash);
      if (!other || !existsSync(other)) {
        const readOnly = read && join(read, kind, hash);
        return readOnly && existsSync(readOnly) ? readOnly : undefined;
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
      if (test && failedBefore.has(hash)) {
        flaky.push(test);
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
        if (searchParams.get("failures") === "keep") writeFileSync(failures, [...new Set([...failedBefore, ...unfinished])].join("\n"));
        const warnings = flaky.map((test) => `::warning::flaky: ${test} passed, and failed before with the same inputs\n`);
        return new Response(warnings.join("") + dropOldest(dir, Number(above)));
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
  const { values } = parseArgs({ options: { dir: string, port: string, from: string, read: string, tests: { type: "boolean" } } });
  const { dir, port, from, read, tests } = values;
  if (!dir || !/^\d+$/.test(port ?? "")) {
    console.error("usage: bazel-results-cache.ts --dir <directory> --port <port> [--from <directory>] [--read <directory>] [--tests]");
    process.exit(2);
  }
  const server = serveResults(resolve(dir), Number(port), { from: from && resolve(from), read: read && resolve(read), tests });
  console.log(`bazel-results-cache: ${resolve(dir)} at ${server.url}`);
}
