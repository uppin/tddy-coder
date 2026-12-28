/**
 * Which runs build the shipped binaries: the check `Release build`
 * (.github/workflows/release-e2e.yml) builds on `master` always, and on a pull request only when
 * the change reaches one of the programs the rolling `snapshot` pre-release packs, or the check itself.
 */

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Change, type Graph, changedScope, parseNameStatus, parseQueryJsonl } from "./bazel-affected";
import { git } from "./real-git";

/** The files the check is made of: a change to one of them builds the release binaries. */
export const OWN_FILES: readonly string[] = [
  ".github/workflows/release-e2e.yml",
  ".github/actions/bazel-setup/action.yml",
  "bazel/binaries.tsv",
  "install",
  "scripts/release-scope.ts",
  "scripts/bazel-bins.sh",
  "scripts/stage-release-set.sh",
  "scripts/bazel-results-cache.ts",
];

/**
 * The labels of the binaries the snapshot packs: the rows of `bazel/binaries.tsv` in the sets
 * `release` or `dist`, plus the `examples/echo_server` example the web-side suites exec, in table
 * order.
 */
export function releasePrograms(table: string): string[] {
  const programs: string[] = [];
  for (const line of table.split("\n")) {
    if (line.trim() === "" || line.startsWith("#")) continue;
    const [name, label, sets] = line.split("\t");
    if (!label) continue;
    const shipped = (sets ?? "").split(",").some((set) => set === "release" || set === "dist");
    if ((shipped || name === "examples/echo_server") && !programs.includes(label)) programs.push(label);
  }
  return programs;
}

/**
 * Whether the release binaries are built: the change can alter how every target builds, reaches
 * one of the `programs` (what the change built or linked), or is one of the check's own files.
 */
export function releaseScope(changes: Change[], graph: Graph, programs: readonly string[]): boolean {
  const { scope, build, link } = changedScope(changes, graph);
  if (scope === "everything") return true;
  const reached = new Set([...build, ...link]);
  if (programs.some((program) => reached.has(program))) return true;
  return changes.some(({ path }) => OWN_FILES.includes(path));
}

// ---------------------------------------------------------------------------
// CLI — the thin face the `select` job of release-e2e.yml calls: the changes of
// the cumulative diff from the merge-base with master, `release=true|false` on
// stdout, the reason on stderr.
// ---------------------------------------------------------------------------

const USAGE = `usage: bun scripts/release-scope.ts --master <ref> --head <sha> --query <jsonl>`;

function parseCliArgs(argv: readonly string[]): { master: string; head: string; query: string } {
  const values = new Map<string, string>();
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (["--master", "--head", "--query"].includes(flag) && !values.has(flag) && argv[i + 1] !== undefined) {
      values.set(flag, argv[++i]);
    } else {
      throw new Error(`release-scope: unexpected argument '${flag}'\n${USAGE}`);
    }
  }
  const [master, head, query] = ["--master", "--head", "--query"].map((flag) => values.get(flag));
  if (!master || !head || !query) throw new Error(`release-scope: wrong arguments\n${USAGE}`);
  return { master, head, query };
}

/** Why the decision came out as it did: the first branch of `releaseScope` that held. */
function reasonFor(changes: Change[], graph: Graph, programs: readonly string[]): string {
  const { scope, reason, build, link } = changedScope(changes, graph);
  if (scope === "everything") return `the change can alter how every target builds: ${reason}`;
  const reached = [...build, ...link].filter((label) => programs.includes(label));
  if (reached.length > 0) return `${reason}: it reaches ${reached.join(", ")}`;
  const own = changes.find(({ path }) => OWN_FILES.includes(path))?.path;
  if (own) return `${own} is one of the files the check is made of`;
  return `${reason}: no shipped binary`;
}

if (import.meta.main) {
  let args: { master: string; head: string; query: string };
  try {
    args = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(2);
  }
  const root = resolve(import.meta.dir, "..");
  const graph = parseQueryJsonl(readFileSync(args.query, "utf8"));
  // Everything since the branch left master, as scripts/bazel-affected.ts selects.
  const base = git(["merge-base", args.master, args.head], root).trim();
  const changes = parseNameStatus(git(["diff", "--name-status", "-z", "--no-renames", base, args.head], root));
  const programs = releasePrograms(readFileSync(join(root, "bazel/binaries.tsv"), "utf8"));
  process.stderr.write(`release-scope: ${reasonFor(changes, graph, programs)}\n`);
  process.stdout.write(`release=${releaseScope(changes, graph, programs)}\n`);
}
