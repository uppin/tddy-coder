import { execFileSync } from "node:child_process";
import { appendFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";

/**
 * The Bazel CI cache's two decisions: what to drop from the repository cache before `master` saves it,
 * and which saved entries to delete afterwards (docs/dev/changesets/2026-12-25-bazel-rust-3-bazel-ci-cache.md,
 * #bazel-rust-3 12/12). The CI cache is Bazel's repository cache (downloads) only: CI runs with no disk
 * cache (`common:ci --disk_cache=`), because a second copy of every output does not fit the runner.
 *
 * Only `master` writes the cache. Before a save, the repository cache is trimmed to this run's working set
 * (Bazel touches a download on every cache hit, so an entry whose mtime is older than a marker written
 * before the build was neither read nor written) and refused above a size ceiling. After a save, every
 * older `master` entry of the same os/arch prefix is deleted, so one entry per prefix remains; a `bazel-`
 * entry on any other ref is deleted too.
 *
 * CLI (.github/workflows/bazel.yml):
 *
 *   bun scripts/bazel-cache.ts prune <repository-cache-dir> --marker <file> --max-gb <n>
 *       trims, prints `save=true|false` for $GITHUB_OUTPUT and the kept size
 *   bun scripts/bazel-cache.ts retention --prefix <bazel-v1-<os>-<arch>-…->
 *       lists the repository's caches with `gh cache list` and deletes with `gh cache delete`
 *   bun scripts/bazel-cache.ts results-retention
 *       the same for the entries that hold compiled results, `bazel-changed-…`
 */

/** One file of the cache. */
export type CacheFile = { path: string; mtimeMs: number; size: number };

/** The entries this run did not touch: modified before the marker was written. */
export function entriesToPrune(entries: CacheFile[], markerMs: number): CacheFile[] {
  return entries.filter((entry) => entry.mtimeMs < markerMs);
}

export type PruneResult = { removed: number; removedBytes: number; keptBytes: number };

/** Every regular file under `dir`, recursively. */
function listFiles(dir: string): CacheFile[] {
  const files: CacheFile[] = [];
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
export function pruneCache(dir: string, markerMs: number): PruneResult {
  let isDirectory = false;
  try {
    isDirectory = statSync(dir).isDirectory();
  } catch {
    isDirectory = false;
  }
  if (!isDirectory) throw new Error(`bazel-cache: the cache ${dir} is not a directory`);
  const files = listFiles(dir);
  const doomed = entriesToPrune(files, markerMs);
  for (const file of doomed) rmSync(file.path);
  const total = files.reduce((sum, file) => sum + file.size, 0);
  const removedBytes = doomed.reduce((sum, file) => sum + file.size, 0);
  return { removed: doomed.length, removedBytes, keptBytes: total - removedBytes };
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
 * all but the newest `keep` (default 1); and every entry of the `family` (default `bazel-v1-`) on a ref
 * other than `master`. Nothing outside the family is ever selected.
 */
export function cachesToDelete(caches: CacheEntry[], options: { prefix: string; family?: string; keep?: number }): CacheEntry[] {
  const { prefix, family = "bazel-v1-", keep = 1 } = options;
  const inFamily = caches.filter((cache) => cache.key.startsWith(family));
  const elsewhere = inFamily.filter((cache) => cache.ref !== MASTER_REF);
  const superseded = inFamily
    .filter((cache) => cache.ref === MASTER_REF && cache.key.startsWith(prefix))
    .sort((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt))
    .slice(keep);
  return [...superseded, ...elsewhere];
}

/**
 * The entries of compiled results to delete. Each run saves one, with everything the one before it held, under a key
 * that ends in its run and attempt. So of a pull request, a branch or `master` only the newest is of use, and of a
 * closed pull request or a deleted branch none. `branches` are full refs, `refs/heads/…`.
 */
export function resultsToDelete(caches: CacheEntry[], live: { openPullRequests: number[]; branches: string[] }): CacheEntry[] {
  const seen = new Set<string>();
  return caches
    .filter((cache) => cache.key.startsWith("bazel-changed-"))
    .sort((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt))
    .filter(({ key, ref }) => {
      const pullRequest = /^refs\/pull\/(\d+)\//.exec(ref)?.[1];
      if (pullRequest && !live.openPullRequests.includes(Number(pullRequest))) return true;
      if (ref.startsWith("refs/heads/") && !live.branches.includes(ref)) return true;
      const line = `${ref} ${key.replace(/-\d+-\d+$/, "")}`;
      const superseded = seen.has(line);
      seen.add(line);
      return superseded;
    });
}

/** What the CLI was asked for. */
export type CliArgs =
  | { command: "prune"; dir: string; marker: string; maxGb: number }
  | { command: "retention"; prefix: string }
  | { command: "results-retention" };

const USAGE = `usage:
  bun scripts/bazel-cache.ts prune <repository-cache-dir> --marker <file> --max-gb <n>
  bun scripts/bazel-cache.ts retention --prefix <prefix>
  bun scripts/bazel-cache.ts results-retention`;

/** Parse the CLI arguments; throws with the usage text on an unknown, missing or repeated one. */
export function parseCliArgs(argv: readonly string[]): CliArgs {
  const [command, ...rest] = argv;
  const allowed = command === "prune" ? ["--marker", "--max-gb"] : command === "retention" ? ["--prefix"] : command === "results-retention" ? [] : null;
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
  if (command === "results-retention") return { command };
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
  return { command, dir, marker, maxGb };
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
  const result = pruneCache(args.dir, markerMs);
  const verdict = sizeVerdict(result.keptBytes, args.maxGb);
  process.stderr.write(
    `bazel-cache: removed ${result.removed} untouched file(s), ${result.removedBytes} bytes; kept ${result.keptBytes} bytes\n${verdict.message}\n`,
  );
  if (!verdict.save) process.stdout.write(`::warning::${verdict.message}\n`);
  writeOutputs({ save: verdict.save, "kept-bytes": result.keptBytes });
}

function cachesNamed(prefix: string): CacheEntry[] {
  return JSON.parse(gh(["cache", "list", "--limit", "100", "--json", "id,key,ref,createdAt,sizeInBytes", "--key", prefix])) as CacheEntry[];
}

function retention(args: Extract<CliArgs, { command: "retention" }>): void {
  const caches = cachesNamed("bazel-");
  deleteCaches(caches, cachesToDelete(caches, { prefix: args.prefix }));
}

function resultsRetention(): void {
  const open = JSON.parse(gh(["pr", "list", "--state", "open", "--limit", "1000", "--json", "number"])) as { number: number }[];
  const caches = cachesNamed("bazel-changed-");
  // Listed after the caches: a branch pushed in between is then not taken for a deleted one.
  const branches = gh(["api", "--paginate", "repos/{owner}/{repo}/git/matching-refs/heads/?per_page=100", "--jq", ".[].ref"]).split("\n").filter(Boolean);
  deleteCaches(caches, resultsToDelete(caches, { openPullRequests: open.map(({ number }) => number), branches }));
}

function deleteCaches(caches: CacheEntry[], doomed: CacheEntry[]): void {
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
    else if (args.command === "retention") retention(args);
    else resultsRetention();
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(1);
  }
}
