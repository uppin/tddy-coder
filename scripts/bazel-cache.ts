import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";

/**
 * The Bazel CI cache's two decisions: what to drop from the repository cache before `master` saves it,
 * and which saved entries to delete afterwards (docs/dev/changesets/2026-12-25-bazel-rust-3-bazel-ci-cache.md,
 * #bazel-rust-3 12/12). The CI cache is Bazel's repository cache (downloads) only: CI runs with no disk
 * cache (`common:ci --disk_cache=`), because a second copy of every output does not fit the runner.
 *
 * Only `master` writes the cache. Before a save, the repository cache is trimmed to this run's working set
 * (Bazel touches a download on every cache hit, so one whose mtime is older than a marker written
 * before the build was neither read nor written), and refused above a size ceiling or when it holds what it held before. After a save, every
 * older `master` entry of the same os/arch prefix is deleted, so one entry per prefix remains; a `bazel-`
 * entry on any other ref is deleted too.
 *
 * CLI (.github/workflows/bazel.yml):
 *
 *   bun scripts/bazel-cache.ts prune <repository-cache-dir> --marker <file> --max-gb <n>
 *       trims, prints `save=true|false` for $GITHUB_OUTPUT and the kept size. The marker, written before the fetch, lists
 *       the files there were
 *   bun scripts/bazel-cache.ts retention --prefix <bazel-v1-<os>-<arch>-…->
 *       lists the repository's caches with `gh cache list` and deletes with `gh cache delete`
 *   bun scripts/bazel-cache.ts results-retention [--closed <pull request>]
 *       the same for the entries that hold compiled results, `bazel-changed-…`, and drops the oldest of pull requests
 *       and branches while all caches together are too large; `--closed` was closed just now, whatever GitHub lists
 */

/** One file of the cache. */
export type CacheFile = { path: string; mtimeMs: number; size: number };

/**
 * The downloads this run did not use: of which no file was modified since the marker was written. A download is a
 * directory: its content, `file`, and an empty `id-…` for each place it came from. Bazel touches only `file` when it
 * uses one, but downloads it again when the `id-…` is missing. So the files of a directory stay or go together.
 */
export function entriesToPrune(entries: CacheFile[], markerMs: number): CacheFile[] {
  const used = new Set(entries.filter((entry) => entry.mtimeMs >= markerMs).map((entry) => dirname(entry.path)));
  return entries.filter((entry) => !used.has(dirname(entry.path)));
}

/** `added`: how many of the files it kept were not there before the fetch. */
export type PruneResult = { removed: number; removedBytes: number; keptBytes: number; added: number };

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

/** Delete, under `dir`, every download not used since `markerMs`; report what was removed and kept. `before`: the files there were then. */
export function pruneCache(dir: string, markerMs: number, before: string[]): PruneResult {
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
  const known = new Set([...before, ...doomed.map(({ path }) => path)]);
  const added = files.filter(({ path }) => !known.has(path)).length;
  const total = files.reduce((sum, file) => sum + file.size, 0);
  const removedBytes = doomed.reduce((sum, file) => sum + file.size, 0);
  return { removed: doomed.length, removedBytes, keptBytes: total - removedBytes, added };
}

export type SaveVerdict = { save: boolean; warn: boolean; message: string };

const GIB = 1024 ** 3;

/**
 * Whether to save a trimmed cache: under a ceiling of `maxGb` GiB, and only when it differs from what was restored, as
 * most pushes change no download. The message names the size and the reason.
 */
export function saveVerdict({ keptBytes, added, removed }: PruneResult, maxGb: number): SaveVerdict {
  const size = `Bazel cache is ${(keptBytes / GIB).toFixed(1)} GiB`;
  if (keptBytes > maxGb * GIB) return { save: false, warn: true, message: `${size}, over the ${maxGb} GiB ceiling — not saved` };
  if (added === 0 && removed === 0) return { save: false, warn: false, message: `${size}, with nothing new in it — not saved again` };
  return { save: true, warn: false, message: `${size}, within the ${maxGb} GiB ceiling` };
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

/** `…-<run>-<attempt>`, the end of the key of an entry of compiled results. */
const RUN = /-(\d+)-\d+$/;

/** The hash of `MODULE.bazel` and `.bazelversion` in the key of an entry of the web checks, after os and arch. */
const WEB_TOOLS_HASH = /^(bazel-changed-web-v1-[^-]+-[^-]+-)[0-9a-f]{64}-/;

/**
 * What an entry of compiled results holds, and whose it is: the entries of one line replace each other. On `master`
 * the hash is not part of it: after a change of the hashed files nothing saves under the old hash again, so the newer
 * hash's entry of the same os, arch and shard replaces the old one's.
 */
const lineOf = ({ key, ref }: CacheEntry) => {
  const name = key.replace(RUN, "");
  return `${ref} ${ref === MASTER_REF ? name.replace(WEB_TOOLS_HASH, "$1") : name}`;
};

/** Whether a run, by its id, is not finished. */
type IsRunning = (run: number) => boolean;

const ofRunningRun = ({ key }: CacheEntry, isRunning: IsRunning) => {
  const run = RUN.exec(key)?.[1];
  return run !== undefined && isRunning(Number(run));
};

const newestFirst = (caches: CacheEntry[]) => caches.toSorted((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt));

/**
 * The entries of compiled results to delete. Each run saves one, with everything the one before it held, under a key
 * that ends in its run and attempt. So of a pull request, a branch or `master` only the newest is of use, and of a
 * closed pull request or a deleted branch none. `branches` are full refs, `refs/heads/…`.
 *
 * The later jobs of a run fail without the entry of its first one. So an entry stays while its run is going, also when
 * a newer one replaced it: two runs of `master` can overlap, as a push and a run started by hand do. And also when its
 * pull request is merged meanwhile: the next clean-up after the run deletes it.
 *
 * The entry of a pull request lacks what the one of `master` holds that its run started from, and the later jobs of
 * the run need both. So one of `master` stays if it was replaced after `pullRequestRunSince`: when the oldest of the
 * pull request runs that are not finished started. Without such a run it is undefined.
 */
export function resultsToDelete(caches: CacheEntry[], live: { openPullRequests: number[]; branches: string[]; pullRequestRunSince?: number; isRunning: IsRunning }): CacheEntry[] {
  /** When the entry looked at last in a line was saved, which is the one that replaced the next. */
  const replacedAt = new Map<string, number>();
  return newestFirst(caches.filter((cache) => cache.key.startsWith("bazel-changed-"))).filter((cache) => {
    const { ref } = cache;
    const pullRequest = /^refs\/pull\/(\d+)\//.exec(ref)?.[1];
    const closed = pullRequest !== undefined && !live.openPullRequests.includes(Number(pullRequest));
    const deleted = ref.startsWith("refs/heads/") && !live.branches.includes(ref);
    if (closed || deleted) return !ofRunningRun(cache, live.isRunning);
    const replaced = replacedAt.get(lineOf(cache));
    replacedAt.set(lineOf(cache), Date.parse(cache.createdAt));
    if (replaced === undefined || ofRunningRun(cache, live.isRunning)) return false;
    return ref !== MASTER_REF || live.pullRequestRunSince === undefined || replaced < live.pullRequestRunSince;
  });
}

/**
 * GitHub keeps 10 GB, and above that drops what was read longest ago, whoever needs it. The difference is room for
 * what the runs save before the next clean-up.
 */
const LIMIT_BYTES = 8.5e9;

/**
 * The entries of compiled results to delete so that all `caches` together fit the limit: first those of `master` that
 * a newer one replaced, then the oldest of pull requests and branches. The newest of `master` stay, which every run
 * starts from, and so does every entry of a run that is not finished. Without the one of `master` that it started from,
 * a pull request's run compiles what it held.
 */
export function overTheLimit(caches: CacheEntry[], { limit, isRunning }: { limit: number; isRunning: IsRunning }): CacheEntry[] {
  let total = caches.reduce((sum, { sizeInBytes }) => sum + sizeInBytes, 0);
  const oldestFirst = newestFirst(caches.filter(({ key }) => key.startsWith("bazel-changed-"))).toReversed();
  const ofMaster = oldestFirst.filter(({ ref }) => ref === MASTER_REF);
  const replaced = ofMaster.filter((cache, at) => ofMaster.slice(at + 1).some((newer) => lineOf(newer) === lineOf(cache)));
  const doomed: CacheEntry[] = [];
  for (const cache of [...replaced, ...oldestFirst.filter(({ ref }) => ref !== MASTER_REF)]) {
    if (total <= limit) break;
    if (ofRunningRun(cache, isRunning)) continue;
    doomed.push(cache);
    total -= cache.sizeInBytes;
  }
  return doomed;
}

/** What the CLI was asked for. */
export type CliArgs =
  | { command: "prune"; dir: string; marker: string; maxGb: number }
  | { command: "retention"; prefix: string }
  | { command: "results-retention"; closed?: number };

const USAGE = `usage:
  bun scripts/bazel-cache.ts prune <repository-cache-dir> --marker <file> --max-gb <n>
  bun scripts/bazel-cache.ts retention --prefix <prefix>
  bun scripts/bazel-cache.ts results-retention [--closed <pull request>]`;

/** Parse the CLI arguments; throws with the usage text on an unknown, missing or repeated one. */
export function parseCliArgs(argv: readonly string[]): CliArgs {
  const [command, ...rest] = argv;
  const allowed = command === "prune" ? ["--marker", "--max-gb"] : command === "retention" ? ["--prefix"] : command === "results-retention" ? ["--closed"] : null;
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
  if (command === "results-retention") {
    const closed = values.get("--closed");
    if (closed === undefined) return { command };
    if (!/^\d+$/.test(closed)) throw new Error(`bazel-cache: --closed needs the number of a pull request\n${USAGE}`);
    return { command, closed: Number(closed) };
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
  const { mtimeMs } = statSync(args.marker);
  const result = pruneCache(args.dir, mtimeMs, readFileSync(args.marker, "utf8").split("\n"));
  const verdict = saveVerdict(result, args.maxGb);
  process.stderr.write(
    `bazel-cache: removed ${result.removed} untouched file(s), ${result.removedBytes} bytes; kept ${result.keptBytes} bytes, with ${result.added} new file(s)\n${verdict.message}\n`,
  );
  if (verdict.warn) process.stdout.write(`::warning::${verdict.message}\n`);
  writeOutputs({ save: verdict.save, "kept-bytes": result.keptBytes });
}

function cachesNamed(prefix?: string): CacheEntry[] {
  const named = prefix ? ["--key", prefix] : [];
  return JSON.parse(gh(["cache", "list", "--limit", "1000", "--json", "id,key,ref,createdAt,sizeInBytes", ...named])) as CacheEntry[];
}

function retention(args: Extract<CliArgs, { command: "retention" }>): void {
  const caches = cachesNamed("bazel-");
  deleteCaches(caches, cachesToDelete(caches, { prefix: args.prefix }));
}

/** Asks GitHub once for each run, whose shards save an entry each. */
function runsOnGitHub(): IsRunning {
  const asked = new Map<number, boolean>();
  return (run) => {
    const known = asked.get(run) ?? gh(["api", `repos/{owner}/{repo}/actions/runs/${run}`, "--jq", ".status"]).trim() !== "completed";
    asked.set(run, known);
    return known;
  };
}

function resultsRetention({ closed }: Extract<CliArgs, { command: "results-retention" }>): void {
  const open = JSON.parse(gh(["pr", "list", "--state", "open", "--limit", "1000", "--json", "number"])) as { number: number }[];
  const caches = cachesNamed();
  // Listed after the caches: a branch pushed in between is then not taken for a deleted one.
  const branches = gh(["api", "--paginate", "repos/{owner}/{repo}/git/matching-refs/heads/?per_page=100", "--jq", ".[].ref"]).split("\n").filter(Boolean);
  const started = ["in_progress", "queued"].flatMap((status) => {
    const runs = JSON.parse(gh(["run", "list", "--event", "pull_request", "--status", status, "--limit", "200", "--json", "startedAt"])) as { startedAt: string }[];
    return runs.map(({ startedAt }) => Date.parse(startedAt));
  });
  const pullRequestRunSince = started.length > 0 ? Math.min(...started) : undefined;
  const openPullRequests = open.map(({ number }) => number).filter((number) => number !== closed);
  const isRunning = runsOnGitHub();
  const unused = resultsToDelete(caches, { openPullRequests, branches, pullRequestRunSince, isRunning });
  const left = caches.filter((cache) => !unused.includes(cache));
  deleteCaches(caches, [...unused, ...overTheLimit(left, { limit: LIMIT_BYTES, isRunning })]);
}

function deleteCaches(caches: CacheEntry[], doomed: CacheEntry[]): void {
  for (const cache of doomed) {
    try {
      gh(["cache", "delete", String(cache.id)]);
    } catch (error) {
      // Several runs clean up at the same time.
      if (!/HTTP 404|could not find a cache/i.test((error as Error).message)) throw error;
      process.stdout.write(`already gone: ${cache.key}\n`);
      continue;
    }
    process.stdout.write(`deleted ${cache.key} (${cache.ref}, ${cache.createdAt}, ${cache.sizeInBytes} bytes)\n`);
  }
  const doomedIds = new Set(doomed.map((cache) => cache.id));
  for (const cache of caches.filter((c) => !doomedIds.has(c.id))) {
    process.stdout.write(`kept ${cache.key} (${cache.ref}, ${cache.createdAt}, ${cache.sizeInBytes} bytes)\n`);
  }
  const kept = caches.filter(({ id }) => !doomedIds.has(id)).reduce((sum, { sizeInBytes }) => sum + sizeInBytes, 0);
  process.stdout.write(`${(kept / 1e9).toFixed(1)} GB kept\n`);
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
    else resultsRetention(args);
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(1);
  }
}
