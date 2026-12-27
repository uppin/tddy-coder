#!/usr/bin/env bun
/**
 * A Bazel HTTP cache in one directory: how a CI job starts from what an earlier run compiled, and hands
 * what it compiled itself to the jobs after it.
 *
 *   bun scripts/bazel-results-cache.ts --dir <directory> --port <port>
 *
 * Not a `--disk_cache`: Bazel always writes to one, so the job that runs the tests would keep a second copy of every
 * test program. Of this one a job can only read, with `--noremote_upload_local_results`.
 *
 * `DELETE /unused` drops every entry that was neither read nor stored since the start, so that what is saved does not
 * grow from run to run. It asks for `--remote_download_outputs=all`: otherwise Bazel leaves files it uses unread.
 */
import { mkdirSync, readdirSync, renameSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

/** `/ac/<sha256>` is the result of an action, `/cas/<sha256>` a file. */
const ENTRY = /^\/(ac|cas)\/([0-9a-f]{64})$/;

export function serveResults(dir: string, port: number): ReturnType<typeof Bun.serve> {
  for (const kind of ["ac", "cas"]) mkdirSync(join(dir, kind), { recursive: true });
  let writes = 0;
  const used = new Set<string>();
  const dropUnused = () => {
    const entries = ["ac", "cas"].flatMap((kind) => readdirSync(join(dir, kind)).map((name) => join(dir, kind, name)));
    const unused = entries.filter((path) => !used.has(path));
    for (const path of unused) rmSync(path);
    return `dropped ${unused.length}, kept ${entries.length - unused.length}\n`;
  };

  return Bun.serve({
    hostname: "127.0.0.1",
    port,
    idleTimeout: 255,
    maxRequestBodySize: 4 * 1024 ** 3,
    async fetch(request) {
      const { pathname } = new URL(request.url);
      if (request.method === "DELETE" && pathname === "/unused") return new Response(dropUnused());
      const [, kind, hash] = ENTRY.exec(pathname) ?? [];
      if (!kind) return new Response("not a cache entry", { status: 400 });
      const path = join(dir, kind, hash);
      used.add(path);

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
