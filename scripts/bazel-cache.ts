import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";

/**
 * The Bazel CI cache's two decisions — what to drop from the disk cache before `master` saves it, and
 * which saved entries to delete afterwards (docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-ci-cache.md,
 * #bazel-rust-3 12/12).
 *
 * Only `master` writes the cache. Before a save, the disk cache is trimmed to this run's working set
 * (entries whose mtime is older than a marker written before the build were neither read nor written)
 * and refused above a size ceiling. After a save, every older `master` entry of the same os/arch prefix
 * is deleted, so one entry per prefix remains; a `bazel-` entry on any other ref is deleted too.
 *
 * CLI (.github/workflows/bazel.yml):
 *
 *   bun scripts/bazel-cache.ts prune <disk-cache-dir> --marker <file> --max-gb <n> [--also <dir>]
 *       trims, counts --also (saved alongside, never trimmed) toward the ceiling, prints `save=true|false` for $GITHUB_OUTPUT and the kept size
 *   bun scripts/bazel-cache.ts retention --prefix <bazel-v1-<os>-<arch>-…->
 *       lists the repository's caches with `gh cache list` and deletes with `gh cache delete`
 */

/** One file of the disk cache. */
export type DiskEntry = { path: string; mtimeMs: number; size: number };

/** The entries this run did not touch: modified before the marker was written. */
export function entriesToPrune(entries: DiskEntry[], markerMs: number): DiskEntry[] {
  return entries.filter((entry) => entry.mtimeMs < markerMs);
}

export type PruneResult = { removed: number; removedBytes: number; keptBytes: number };

/** Every regular file under `dir`, recursively. */
function listFiles(dir: string): DiskEntry[] {
  const files: DiskEntry[] = [];
  for (const dirent of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, dirent.name);
    if (dirent.isDirectory()) {
      files.push(...listFiles(path));
    } else if (dirent.isFile()) {
      const { mtimeMs, size } = statSync(path);
      files.push({ path, mtimeMs, size });
    }
  }
  return files;
}

/** Delete, under `dir`, every file modified before `markerMs`; report what was removed and kept. */
export function pruneDiskCache(dir: string, markerMs: number): PruneResult {
  let isDirectory = false;
  try {
    isDirectory = statSync(dir).isDirectory();
  } catch {
    isDirectory = false;
  }
  if (!isDirectory) throw new Error(`bazel-cache: the disk cache ${dir} is not a directory`);
  const files = listFiles(dir);
  const doomed = entriesToPrune(files, markerMs);
  for (const file of doomed) rmSync(file.path);
  const total = files.reduce((sum, file) => sum + file.size, 0);
  const removedBytes = doomed.reduce((sum, file) => sum + file.size, 0);
  return { removed: doomed.length, removedBytes, keptBytes: total - removedBytes };
}

/** The bytes of every regular file under `dir`; a directory that does not exist holds none. */
export function directoryBytes(dir: string): number {
  if (!existsSync(dir)) return 0;
  return listFiles(dir).reduce((sum, file) => sum + file.size, 0);
}

export type SizeVerdict = { save: boolean; message: string };

const GIB = 1024 ** 3;

/** Whether a cache of `bytes` may be saved under a ceiling of `maxGb` GiB; the message names both. */
export function sizeVerdict(bytes: number, maxGb: number): SizeVerdict {
  const size = `${(bytes / GIB).toFixed(1)} GiB`;
  if (bytes > maxGb * GIB) return { save: false, message: `Bazel cache is ${size}, over the ${maxGb} GiB ceiling — not saved` };
  return { save: true, message: `Bazel cache is ${size}, within the ${maxGb} GiB ceiling` };
}

/** One Actions cache entry, as `gh cache list --json id,key,ref,createdAt,sizeInBytes` reports it. */
export type CacheEntry = { id: number; key: string; ref: string; createdAt: string; sizeInBytes: number };

const MASTER_REF = "refs/heads/master";

/**
 * The entries to delete after a `master` save: of the `master` entries whose key starts with `prefix`,
 * all but the newest `keep` (default 1); and every entry of the `family` (default `bazel-`) on a ref
 * other than `master`. Nothing outside the family is ever selected.
 */
export function cachesToDelete(caches: CacheEntry[], options: { prefix: string; family?: string; keep?: number }): CacheEntry[] {
  const { prefix, family = "bazel-", keep = 1 } = options;
  const inFamily = caches.filter((cache) => cache.key.startsWith(family));
  const elsewhere = inFamily.filter((cache) => cache.ref !== MASTER_REF);
  const superseded = inFamily
    .filter((cache) => cache.ref === MASTER_REF && cache.key.startsWith(prefix))
    .sort((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt))
    .slice(keep);
  return [...superseded, ...elsewhere];
}

/** What the CLI was asked for. */
export type CliArgs =
  | { command: "prune"; dir: string; marker: string; maxGb: number; also?: string }
  | { command: "retention"; prefix: string };

const USAGE = `usage:
  bun scripts/bazel-cache.ts prune <disk-cache-dir> --marker <file> --max-gb <n> [--also <dir>]
  bun scripts/bazel-cache.ts retention --prefix <prefix>`;

/** Parse the CLI arguments; throws with the usage text on an unknown, missing or repeated one. */
export function parseCliArgs(argv: readonly string[]): CliArgs {
  const [command, ...rest] = argv;
  const allowed = command === "prune" ? ["--marker", "--max-gb", "--also"] : command === "retention" ? ["--prefix"] : null;
  if (!allowed) throw new Error(`bazel-cache: unknown command '${command ?? ""}'\n${USAGE}`);
  const values = new Map<string, string>();
  const positional: string[] = [];
  for (let i = 0; i < rest.length; i++) {
    const arg = rest[i];
    if (allowed.includes(arg) && !values.has(arg) && rest[i + 1] !== undefined) {
      values.set(arg, rest[++i]);
    } else if (command === "prune" && !arg.startsWith("--") && positional.length === 0) {
      positional.push(arg);
    } else {
      throw new Error(`bazel-cache: unexpected argument '${arg}'\n${USAGE}`);
    }
  }
  if (command === "retention") {
    const prefix = values.get("--prefix");
    if (!prefix) throw new Error(`bazel-cache: retention needs --prefix\n${USAGE}`);
    return { command, prefix };
  }
  const [dir] = positional;
  const marker = values.get("--marker");
  const maxGbText = values.get("--max-gb");
  const maxGb = Number(maxGbText);
  if (!dir || !marker || !maxGbText || !Number.isFinite(maxGb) || maxGb <= 0) {
    throw new Error(`bazel-cache: prune needs a directory, --marker and a positive --max-gb\n${USAGE}`);
  }
  const also = values.get("--also");
  return also === undefined ? { command, dir, marker, maxGb } : { command, dir, marker, maxGb, also };
}

/** `key=value` lines for the step's outputs: into $GITHUB_OUTPUT when Actions set it, else stdout. */
function writeOutputs(outputs: Record<string, string | number | boolean>): void {
  const text = Object.entries(outputs)
    .map(([key, value]) => `${key}=${value}\n`)
    .join("");
  const file = process.env.GITHUB_OUTPUT;
  if (file) appendFileSync(file, text);
  else process.stdout.write(text);
}

function gh(args: string[]): string {
  try {
    return execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  } catch (error) {
    const stderr = String((error as { stderr?: unknown }).stderr ?? "").trim();
    throw new Error(`bazel-cache: gh ${args.join(" ")} failed${stderr ? `: ${stderr}` : ""}`);
  }
}

function prune(args: Extract<CliArgs, { command: "prune" }>): void {
  const markerMs = statSync(args.marker).mtimeMs;
  const result = pruneDiskCache(args.dir, markerMs);
  // A directory saved in the same entry (the repository cache) is not trimmed, but it counts.
  const alsoBytes = args.also ? directoryBytes(args.also) : 0;
  const verdict = sizeVerdict(result.keptBytes + alsoBytes, args.maxGb);
  process.stderr.write(
    `bazel-cache: removed ${result.removed} untouched file(s), ${result.removedBytes} bytes; kept ${result.keptBytes} bytes` +
      (args.also ? `, plus ${alsoBytes} bytes in ${args.also}` : "") +
      `\n${verdict.message}\n`,
  );
  if (!verdict.save) process.stdout.write(`::warning::${verdict.message}\n`);
  writeOutputs({ save: verdict.save, "kept-bytes": result.keptBytes + alsoBytes });
}

function retention(args: Extract<CliArgs, { command: "retention" }>): void {
  const listing = gh(["cache", "list", "--limit", "100", "--json", "id,key,ref,createdAt,sizeInBytes", "--key", "bazel-"]);
  const caches = JSON.parse(listing) as CacheEntry[];
  const doomed = cachesToDelete(caches, { prefix: args.prefix });
  for (const cache of doomed) {
    gh(["cache", "delete", String(cache.id)]);
    process.stdout.write(`deleted ${cache.key} (${cache.ref}, ${cache.createdAt}, ${cache.sizeInBytes} bytes)\n`);
  }
  const doomedIds = new Set(doomed.map((cache) => cache.id));
  for (const cache of caches.filter((c) => !doomedIds.has(c.id))) {
    process.stdout.write(`kept ${cache.key} (${cache.ref}, ${cache.createdAt}, ${cache.sizeInBytes} bytes)\n`);
  }
}

if (import.meta.main) {
  let args: CliArgs;
  try {
    args = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(2);
  }
  try {
    if (args.command === "prune") prune(args);
    else retention(args);
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(1);
  }
}
