/**
 * Which runs build what, for the checks of .github/workflows/release-e2e.yml. On `master` they all
 * always do; on a pull request only when the change reaches what the check builds, or the check
 * itself:
 *
 *   Release build    the binaries the rolling `snapshot` pre-release packs (releaseScope)
 *   E2E rig build    the e2e rigs, which start the shipped program from outside (e2eScope)
 *   E2E tests        the e2e tests, run with what the two builds made (e2eScope); they build the
 *                    release binaries too, because the rigs run against them (selection)
 */

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Change, type Graph, changedScope, parseNameStatus, parseQueryJsonl } from "./bazel-affected";
import { git } from "./real-git";

/** The files the release check is made of: a change to one of them builds the release binaries. */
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

/** The files the rig check is made of: a change to one of them builds the e2e rigs. */
export const RIG_FILES: readonly string[] = [
  ".github/workflows/release-e2e.yml",
  ".github/actions/bazel-setup/action.yml",
  "scripts/release-scope.ts",
  "scripts/bazel-e2e.sh",
  "scripts/bazel-livekit.sh",
  "scripts/livekit-ci-server.sh",
  "scripts/dev-livekit.sh",
  ".config/livekit-server.image",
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
  return decidedBy(changes, graph, new Set(programs), OWN_FILES, "no shipped binary").builds;
}

/** The labels of the rules tagged `e2e`: the e2e rigs' tests. */
const e2eRigs = (graph: Graph) =>
  new Set(graph.rules.filter((rule) => rule.tags.includes("e2e")).map((rule) => rule.label));

/**
 * Whether the e2e rigs are built: the change can alter how every target builds, reaches a rule
 * tagged `e2e` — among them the non-hermetic LiveKit rig, which is linked, not run — or is one of
 * the check's own files.
 */
export function e2eScope(changes: Change[], graph: Graph): boolean {
  return decidedBy(changes, graph, e2eRigs(graph), RIG_FILES, "no e2e rig").builds;
}

/** Whether a check builds, and the first reason that decided: the two scope questions share it. */
function decidedBy(changes: Change[], graph: Graph, wanted: ReadonlySet<string>, own: readonly string[], nothing: string): { builds: boolean; reason: string } {
  const { scope, reason, build, tests, link } = changedScope(changes, graph);
  if (scope === "everything") return { builds: true, reason: `the change can alter how every target builds: ${reason}` };
  // What the change built, what it runs, and what it only links: a rig that needs something of
  // the host, the LiveKit one among them, is linked rather than run.
  const reached = [...build, ...tests, ...link].filter((label) => wanted.has(label));
  if (reached.length > 0) return { builds: true, reason: `${reason}: it reaches ${reached.join(", ")}` };
  const file = changes.find(({ path }) => own.includes(path))?.path;
  if (file) return { builds: true, reason: `${file} is one of the files the check is made of` };
  return { builds: false, reason: `${reason}: ${nothing}` };
}

/** What the checks of the run build: `release` is true also when only `e2e` asks for it, because the rigs run against the release binaries. */
export function selection(changes: Change[], graph: Graph, programs: readonly string[]): { release: boolean; releaseReason: string; e2e: boolean; e2eReason: string } {
  const e2e = decidedBy(changes, graph, e2eRigs(graph), RIG_FILES, "no e2e rig");
  const release = decidedBy(changes, graph, new Set(programs), OWN_FILES, "no shipped binary");
  return {
    e2e: e2e.builds,
    e2eReason: e2e.reason,
    release: release.builds || e2e.builds,
    releaseReason:
      release.builds || !e2e.builds
        ? release.reason
        : `${e2e.reason}: the rigs run against the release binaries, so they are built for them to run against`,
  };
}

// ---------------------------------------------------------------------------
// CLI — the thin face the `select` job of release-e2e.yml calls: the changes of
// the cumulative diff from the merge-base with master, `release=true|false`
// and `e2e=true|false` on stdout, one reason for each on stderr.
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
  const chosen = selection(changes, graph, programs);
  process.stderr.write(`release-scope: ${chosen.releaseReason}\ne2e-scope: ${chosen.e2eReason}\n`);
  process.stdout.write(`release=${chosen.release}\ne2e=${chosen.e2e}\n`);
}
