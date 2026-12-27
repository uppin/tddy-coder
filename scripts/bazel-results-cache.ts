#!/usr/bin/env bun
/**
 * A Bazel HTTP cache in one directory: how one CI job hands what it compiled to the jobs after it.
 *
 *   bun scripts/bazel-results-cache.ts --dir <directory> --port <port>
 *
 * Not a `--disk_cache`: Bazel always writes to one, so the job that runs the tests would keep a second copy of every
 * test program. Of this one a job can only read, with `--noremote_upload_local_results`.
 */
import { mkdirSync, renameSync } from "node:fs";
import { join, resolve } from "node:path";

/** `/ac/<sha256>` is the result of an action, `/cas/<sha256>` a file. */
const ENTRY = /^\/(ac|cas)\/([0-9a-f]{64})$/;

export function serveResults(dir: string, port: number): ReturnType<typeof Bun.serve> {
  for (const kind of ["ac", "cas"]) mkdirSync(join(dir, kind), { recursive: true });
  let writes = 0;

  return Bun.serve({
    hostname: "127.0.0.1",
    port,
    idleTimeout: 255,
    maxRequestBodySize: 4 * 1024 ** 3,
    async fetch(request) {
      const [, kind, hash] = ENTRY.exec(new URL(request.url).pathname) ?? [];
      if (!kind) return new Response("not a cache entry", { status: 400 });
      const path = join(dir, kind, hash);

      if (request.method === "PUT") {
        // Renamed into place, so that no reader and no saved cache sees half a file.
        const partial = `${path}.${writes++}.partial`;
        await Bun.write(partial, await request.arrayBuffer());
        renameSync(partial, path);
        return new Response(null, { status: 204 });
      }
      const file = Bun.file(path);
      return (await file.exists()) ? new Response(file) : new Response(null, { status: 404 });
    },
  });
}

if (import.meta.main) {
  const [dirFlag, dir, portFlag, port, ...rest] = process.argv.slice(2);
  if (dirFlag !== "--dir" || !dir || portFlag !== "--port" || !/^\d+$/.test(port ?? "") || rest.length > 0) {
    console.error("usage: bazel-results-cache.ts --dir <directory> --port <port>");
    process.exit(2);
  }
  const server = serveResults(resolve(dir), Number(port));
  console.log(`bazel-results-cache: ${resolve(dir)} at ${server.url}`);
}
