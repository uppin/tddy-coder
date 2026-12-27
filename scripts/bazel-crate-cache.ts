#!/usr/bin/env bun
/**
 * A Bazel HTTP cache in one directory, for the compiled third-party crates CI keeps between runs.
 *
 *   bun scripts/bazel-crate-cache.ts --dir <directory> --port <port>
 *
 * Bazel sends it every result except those of this workspace's own targets, which carry the tag
 * `no-remote-cache-upload` (`_own` in bazel/rust.bzl). So the directory holds third-party code only, small
 * enough for GitHub's cache. A `--disk_cache` cannot do this: it stores every output, whatever its tags.
 */
import { mkdirSync, renameSync } from "node:fs";
import { join, resolve } from "node:path";

/** `/ac/<sha256>` is the result of an action, `/cas/<sha256>` a file. */
const ENTRY = /^\/(ac|cas)\/([0-9a-f]{64})$/;

export function serveCrateCache(dir: string, port: number): ReturnType<typeof Bun.serve> {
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
    console.error("usage: bazel-crate-cache.ts --dir <directory> --port <port>");
    process.exit(2);
  }
  const server = serveCrateCache(resolve(dir), Number(port));
  console.log(`bazel-crate-cache: ${resolve(dir)} at ${server.url}`);
}
