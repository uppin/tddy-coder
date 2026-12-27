#!/usr/bin/env bun
/**
 * A Bazel HTTP cache in one directory: how a CI job starts from what earlier runs compiled, and hands
 * what it compiled itself to the jobs after it.
 *
 *   bun scripts/bazel-results-cache.ts --dir <directory> --port <port> [--from <directory>]
 *
 * `--from` is a second directory, which is only read: what Bazel takes from there is added to `--dir`. So `--dir`
 * ends up with what it held, what this run compiled, and what this run used of the other one.
 *
 * `DELETE /oldest?above=<bytes>` drops the entries used longest ago until no more than that many bytes are left.
 *
 * Not a `--disk_cache`: Bazel always writes to one, so the job that runs the tests would keep a second copy of every
 * test program. Of this one a job can only read, with `--noremote_upload_local_results`.
 */
import { existsSync, linkSync, mkdirSync, readdirSync, renameSync, rmSync, statSync, utimesSync } from "node:fs";
import { join, resolve } from "node:path";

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

export function serveResults(dir: string, port: number, from?: string): ReturnType<typeof Bun.serve> {
  for (const kind of KINDS) mkdirSync(join(dir, kind), { recursive: true });
  let writes = 0;

  /** Where an entry is in `dir`, taken over from `from` if only that has it. */
  const found = (kind: string, hash: string): string | undefined => {
    const path = join(dir, kind, hash);
    const other = from && join(from, kind, hash);
    if (!existsSync(path)) {
      if (!other || !existsSync(other)) return undefined;
      linkSync(other, path);
    }
    // The time of the last use, which the saved cache keeps.
    const now = new Date();
    utimesSync(path, now, now);
    return path;
  };

  return Bun.serve({
    hostname: "127.0.0.1",
    port,
    idleTimeout: 255,
    maxRequestBodySize: 4 * 1024 ** 3,
    async fetch(request) {
      const { pathname, searchParams } = new URL(request.url);
      if (request.method === "DELETE" && pathname === "/oldest") {
        const above = searchParams.get("above") ?? "";
        return /^\d+$/.test(above) ? new Response(dropOldest(dir, Number(above))) : new Response("above=<bytes> is missing", { status: 400 });
      }
      const [, kind, hash] = ENTRY.exec(pathname) ?? [];
      if (!kind) return new Response("not a cache entry", { status: 400 });

      if (request.method === "PUT") {
        // Renamed into place, so that no reader sees half a file.
        const path = join(dir, kind, hash);
        const partial = `${path}.${writes++}.partial`;
        await Bun.write(partial, await request.arrayBuffer());
        renameSync(partial, path);
        return new Response(null, { status: 204 });
      }
      const path = found(kind, hash);
      return path ? new Response(Bun.file(path)) : new Response(null, { status: 404 });
    },
  });
}

if (import.meta.main) {
  const [dirFlag, dir, portFlag, port, fromFlag, from, ...rest] = process.argv.slice(2);
  const wrongFrom = fromFlag !== undefined && (fromFlag !== "--from" || !from);
  if (dirFlag !== "--dir" || !dir || portFlag !== "--port" || !/^\d+$/.test(port ?? "") || wrongFrom || rest.length > 0) {
    console.error("usage: bazel-results-cache.ts --dir <directory> --port <port> [--from <directory>]");
    process.exit(2);
  }
  const server = serveResults(resolve(dir), Number(port), from && resolve(from));
  console.log(`bazel-results-cache: ${resolve(dir)} at ${server.url}`);
}
