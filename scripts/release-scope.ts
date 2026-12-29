/**
 * Which runs build what, for the checks of .github/workflows/release-e2e.yml. On `master` they all
 * always do; on a pull request only when the change reaches what the check builds, or the check
 * itself:
 *
 *   Release build    the binaries the rolling `snapshot` pre-release packs (releaseScope)
 *   E2E rig build    the e2e rigs, which start the shipped program from outside (e2eScope)
 *   E2E tests        the e2e tests, run with what the two builds made (e2eScope); they build the
 *                    release binaries too, because the rigs run against them (selection)
 *   Web tests with   the web suites that start a Rust program, run with the release binaries
 *   Rust programs    (webRustScope); they build those too (selection)
 */

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Change, type Graph, changedScope, parseNameStatus, parseQueryJsonl } from "./bazel-affected";
import { filesAt, git } from "./real-git";
import { type Workspace, affectedPackages, readWorkspace } from "./web-workspace";
import { type Verdict, workspaceLines } from "./workspace-lines";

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

/** The files the web tests with Rust programs are run by: a change to one of them runs the suites. */
export const WEB_RUST_FILES: readonly string[] = [
  ".github/workflows/release-e2e.yml",
  ".github/actions/bazel-setup/action.yml",
  "scripts/release-scope.ts",
  "scripts/web-workspace.ts",
  "scripts/bazel-web-rust.sh",
  "scripts/bazel-prebuilt.sh",
  "scripts/bazel-livekit.sh",
  "scripts/livekit-ci-server.sh",
  "scripts/dev-livekit.sh",
  ".config/livekit-server.image",
  "scripts/bazel-results-cache.ts",
  "scripts/test-each.ts",
  "scripts/vite-prebundle.ts",
  "bazel/web.bzl",
  "bazel/bun_test.sh.tpl",
  "bazel/web-bundle-driver.mjs",
  "bazel/web-component-driver.mjs",
  "bazel/web-component-port.mjs",
];

/**
 * The web packages whose change runs those suites, itself or through a package that depends on it:
 * the two that hold them, and tddy-web, whose bundle tddy-coder serves to one of them.
 */
export const WEB_RUST_PACKAGES: readonly string[] = ["tddy-livekit-rpc-web", "tddy-rust-typescript-tests", "tddy-web"];

/** What every web package is installed from, beside the files that can change how every target builds. */
const WEB_GLOBAL_INPUTS: readonly string[] = ["package.json", "bun.lock", "bunfig.toml", "pnpm-lock.yaml"];

/** The labels of the two programs the suites start, from `bazel/binaries.tsv`. */
export function webRustPrograms(table: string): string[] {
  return ["tddy-coder", "examples/echo_server"].map((wanted) => {
    const label = table.split("\n").map((line) => line.split("\t")).find(([name]) => name === wanted)?.[1];
    if (!label) throw new Error(`release-scope: bazel/binaries.tsv has no row '${wanted}'`);
    return label;
  });
}

/** What the web tests with Rust programs are made of: the two programs, and the workspace of the web packages. */
export type WebRust = { programs: readonly string[]; workspace: Workspace };

/**
 * Whether the web tests with Rust programs run: the change can alter how every target builds,
 * reaches one of the two programs, is one of the files the suites are run by, or affects one of
 * `WEB_RUST_PACKAGES`. A document affects no package.
 */
export function webRustScope(changes: Change[], graph: Graph, web: WebRust): boolean {
  return webRustDecided(changes, graph, web).builds;
}

function webRustDecided(changes: Change[], graph: Graph, web: WebRust, workspace?: Verdict): { builds: boolean; reason: string } {
  const decided = decidedBy(changes, graph, new Set(web.programs), WEB_RUST_FILES, "no program and no package of the web tests with Rust programs", workspace);
  if (decided.builds) return decided;
  const code = changes.map(({ path }) => path).filter((path) => !path.endsWith(".md"));
  const affected = affectedPackages(code, web.workspace, WEB_GLOBAL_INPUTS);
  const reached = WEB_RUST_PACKAGES.filter((name) => affected.has(name));
  return reached.length > 0 ? { builds: true, reason: `the change affects ${reached.join(", ")}` } : decided;
}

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
function decidedBy(changes: Change[], graph: Graph, wanted: ReadonlySet<string>, own: readonly string[], nothing: string, workspace?: Verdict): { builds: boolean; reason: string } {
  const { scope, reason, build, tests, link } = changedScope(changes, graph, { workspace });
  if (scope === "everything") return { builds: true, reason: `the change can alter how every target builds: ${reason}` };
  // What the change built, what it runs, and what it only links: a rig that needs something of
  // the host, the LiveKit one among them, is linked rather than run.
  const reached = [...build, ...tests, ...link].filter((label) => wanted.has(label));
  if (reached.length > 0) return { builds: true, reason: `${reason}: it reaches ${reached.join(", ")}` };
  const file = changes.find(({ path }) => own.includes(path))?.path;
  if (file) return { builds: true, reason: `${file} is one of the files the check is made of` };
  return { builds: false, reason: `${reason}: ${nothing}` };
}

/**
 * What the checks of the run build and run. `release` is true also when only `e2e` or `webRust` asks
 * for it, because the rigs and the web suites run against the release binaries.
 */
export function selection(changes: Change[], graph: Graph, programs: readonly string[], web: WebRust, workspace?: Verdict): { release: boolean; releaseReason: string; e2e: boolean; e2eReason: string; webRust: boolean; webRustReason: string } {
  const e2e = decidedBy(changes, graph, e2eRigs(graph), RIG_FILES, "no e2e rig", workspace);
  const release = decidedBy(changes, graph, new Set(programs), OWN_FILES, "no shipped binary", workspace);
  const webRust = webRustDecided(changes, graph, web, workspace);
  const runsAgainstThem = e2e.builds
    ? `the e2e rigs run against the release binaries (${e2e.reason})`
    : webRust.builds
      ? `the web tests with Rust programs run against the release binaries (${webRust.reason})`
      : undefined;
  return {
    e2e: e2e.builds,
    e2eReason: e2e.reason,
    webRust: webRust.builds,
    webRustReason: webRust.reason,
    release: release.builds || e2e.builds || webRust.builds,
    releaseReason: release.builds ? release.reason : (runsAgainstThem ?? release.reason),
  };
}

// ---------------------------------------------------------------------------
// CLI — the thin face the `select` job of release-e2e.yml calls: the changes of
// the cumulative diff from the merge-base with master, `release=true|false`,
// `e2e=true|false` and `web_rust=true|false` on stdout, one reason for each on stderr.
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
  const table = readFileSync(join(root, "bazel/binaries.tsv"), "utf8");
  const web = { programs: webRustPrograms(table), workspace: readWorkspace(root) };
  const lines = workspaceLines(changes, filesAt(base, root), filesAt(args.head, root));
  const chosen = selection(changes, graph, releasePrograms(table), web, lines);
  process.stderr.write(`release-scope: ${chosen.releaseReason}\ne2e-scope: ${chosen.e2eReason}\nweb-rust-scope: ${chosen.webRustReason}\n`);
  process.stdout.write(`release=${chosen.release}\ne2e=${chosen.e2e}\nweb_rust=${chosen.webRust}\n`);
}
