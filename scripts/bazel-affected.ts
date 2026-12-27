/**
 * Which Bazel targets a pull request reaches — the selection behind the `Bazel` PR check
 * (docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-pr-checks.md, #bazel-rust-3 11/12).
 *
 * Modes:
 *   full      a changed path can change how every target builds (MODULE.bazel, bazel/, Cargo.lock, …)
 *             or the run is a dispatch: every target is selected — fail-closed
 *   affected  the targets whose inputs changed, plus every target that depends on them, transitively
 *   none      no changed path is an input of any Bazel target
 *
 * The graph is one `bazel query //... --output=streamed_jsonproto`; the reverse closure is computed
 * here, so the selection is a pure function testable without git, GitHub or Bazel.
 *
 * CLI (the `Bazel` job in .github/workflows/bazel.yml):
 *
 *   bun scripts/bazel-affected.ts --master <ref> --head <sha> --query <jsonl> --out <list>
 *   bun scripts/bazel-affected.ts --all --query <jsonl> --out <list>
 *
 * writes the selection as a scripts/bazel-acceptance.sh list to <list> and prints `mode=<value>` and
 * `targets=<count>`, the lines the workflow appends to $GITHUB_OUTPUT.
 *
 * With `--lint-out <labels>` instead of `--out` it selects for the lint: it writes the Rust targets the change is
 * in for scripts/bazel-lint.sh, one label a line, and prints `lint=<everything|changed|none>`. Those include the
 * `manual` ones, which the list leaves out: a build script's binary is one.
 */

import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { git } from "./real-git";

/** One changed path of the diff. `D` is a deletion; a rename arrives as a `D` of the old path and an `A` of the new. */
export type Change = { status: "A" | "M" | "D"; path: string };

/** A rule of the main repository as `bazel query` reports it. */
export type Rule = {
  /** `//pkg:name`, `//:name` for the root package */
  label: string;
  /** the rule class, e.g. `rust_library`, `rust_test`, `filegroup` */
  kind: string;
  tags: string[];
  /** every label the rule reads — `ruleInput`: rules and source files, main repo and external */
  inputs: string[];
  /** the files it compiles: its `srcs` */
  sources?: string[];
  /** the target a unit test is built from: its `crate` */
  crate?: string;
};

export type Graph = {
  rules: Rule[];
  /** the main repository's packages, as paths (`packages/tddy-core`, `""` for the root) */
  packages: string[];
};

/** A test that needs a host capability Bazel's sandbox lacks: built, not run. */
export type NonhermeticTest = { tag: string; label: string };

export type Selection = {
  mode: "full" | "affected" | "none";
  /** why: the full-rebuild trigger, or a count of the seeds */
  reason: string;
  /** the labels the changes seeded (files and whole-package rules), sorted */
  seeds: string[];
  /** non-test targets to build, sorted */
  build: string[];
  /** hermetic test targets to build and run, sorted */
  test: string[];
  /** non-hermetic test targets to build only, sorted by label */
  nonhermetic: NonhermeticTest[];
};

/** Root-level paths that can change how every target builds, with why. */
const FULL_REBUILD_FILES: ReadonlyMap<string, string> = new Map([
  ["MODULE.bazel", "the Bazel module (toolchains, rules, crate resolution)"],
  [".bazelversion", "the Bazel version"],
  [".bazelrc", "the Bazel flags"],
  [".bazelignore", "the directories Bazel loads"],
  ["REPO.bazel", "the repository's defaults and ignored directories"],
  ["BUILD.bazel", "the root package (workspace members, exported manifests)"],
  ["Cargo.lock", "the third-party crate resolution"],
  ["scripts/bazel-capabilities.sh", "what the runner the check drives asks of the host"],
  ["scripts/bazel-affected.ts", "the target selection itself"],
  ["scripts/bazel-acceptance.sh", "the runner the check drives"],
  ["scripts/bazel-run.sh", "how the check's scripts run Bazel"],
  ["scripts/bazel-shards.ts", "the split of the selection into shards"],
  ["scripts/bazel-junit.ts", "the check's test report"],
  ["scripts/bazel-release-check.sh", "the check of the release build"],
  ["scripts/bazel-coverage-check.ts", "the real coverage capture the check runs"],
  // `manual`, so no selection builds them: a change to the canary is proven only by running the check.
  ["tools/release-canary/BUILD.bazel", "the canary of the release build check"],
  ["tools/release-canary/debug_only_call.rs", "the canary of the release build check"],
  ["scripts/real-git.ts", "the git the selection reads the diff with"],
  [".github/workflows/bazel.yml", "the Bazel check itself"],
  [".github/workflows/build-gate.yml", "the gate that decides whether the check runs"],
]);

/**
 * Why a changed path forces a full rebuild, or `null` when it does not. A path that can change how
 * every target builds — the module, the toolchain and macro files, the crate resolution, the
 * selection machinery itself — is a full rebuild.
 */
export function fullRebuildReason(path: string): string | null {
  const exact = FULL_REBUILD_FILES.get(path);
  if (exact) return `${path}: ${exact}`;
  // bazel/acceptance/ holds the developers' acceptance lists, which no target reads.
  if (path.startsWith("bazel/") && !path.startsWith("bazel/acceptance/")) {
    return `${path}: the shared macros, toolchains and patches`;
  }
  if (path.endsWith(".bzl")) return `${path}: a Starlark extension any package may load`;
  if (path === "Cargo.toml" || path.endsWith("/Cargo.toml")) {
    return `${path}: crate_universe re-resolves every crate from the manifests`;
  }
  return null;
}

/** The fields of one `streamed_jsonproto` line this script reads. */
type QueryLine = {
  type?: string;
  rule?: {
    name?: string;
    ruleClass?: string;
    attribute?: Array<{ name?: string; stringValue?: string; stringListValue?: string[] }>;
    ruleInput?: string[];
  };
};

const isMainRepoLabel = (label: string) => label.startsWith("//");
/** The package path of a main-repository label: `//pkg/sub:name` → `pkg/sub`. */
const packageOfLabel = (label: string) => label.slice(2, label.indexOf(":"));

/** Read `bazel query //... --output=streamed_jsonproto` output into the graph. */
export function parseQueryJsonl(text: string): Graph {
  const rules: Rule[] = [];
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    const { type, rule } = JSON.parse(line) as QueryLine;
    if (type !== "RULE" || !rule?.name || !isMainRepoLabel(rule.name)) continue;
    const crate = rule.attribute?.find((a) => a.name === "crate")?.stringValue;
    rules.push({
      label: rule.name,
      kind: rule.ruleClass ?? "",
      tags: rule.attribute?.find((a) => a.name === "tags")?.stringListValue ?? [],
      inputs: rule.ruleInput ?? [],
      sources: rule.attribute?.find((a) => a.name === "srcs")?.stringListValue ?? [],
      ...(crate ? { crate } : {}),
    });
  }
  // A package is known from its rules and from the main-repository files rules read, so a package
  // that only exports files still owns them.
  const labels = rules.flatMap((r) => [r.label, ...r.inputs.filter(isMainRepoLabel)]);
  return { rules, packages: [...new Set(labels.map(packageOfLabel))] };
}

/** The nearest package containing `path`: the longest package path that is a directory prefix of it. */
function packageOf(path: string, packages: readonly string[]): string {
  let best = "";
  for (const pkg of packages) {
    if (pkg !== "" && path.startsWith(`${pkg}/`) && pkg.length > best.length) best = pkg;
  }
  return best;
}

const fileLabel = (path: string, pkg: string) => `//${pkg}:${pkg === "" ? path : path.slice(pkg.length + 1)}`;
const isBuildFile = (path: string, pkg: string) => path === (pkg === "" ? "BUILD.bazel" : `${pkg}/BUILD.bazel`);

/** Tags the `tddy_rust_crate` macro puts on every non-hermetic test beside its capability tag. */
const NOT_A_CAPABILITY = new Set(["external", "no-sandbox", "nonhermetic", "manual"]);
const isTest = (rule: Rule) => rule.kind.endsWith("_test");
const isManual = (rule: Rule) => rule.tags.includes("manual");
const isNonhermetic = (rule: Rule) => rule.tags.includes("nonhermetic");
/** A test may carry several: a jail test is a `cgroups` test on Linux and a `seatbelt` test on macOS. */
const capabilityTags = (rule: Rule) => {
  const tags = rule.tags.filter((t) => !NOT_A_CAPABILITY.has(t));
  return tags.length > 0 ? tags : ["nonhermetic"];
};
const sorted = (values: Iterable<string>) => [...values].sort();

/** The labels a change list seeds: changed inputs; for deletions and BUILD files, the package's rules and the files others read. */
function seedsOf(changes: Change[], graph: Graph): Set<string> {
  const inputs = new Set(graph.rules.flatMap((r) => r.inputs));
  const seeds = new Set<string>();
  for (const change of changes) {
    const pkg = packageOf(change.path, graph.packages);
    if (change.status === "D" || isBuildFile(change.path, pkg)) {
      // Something in the package may have globbed the file, or the package's targets changed.
      for (const r of graph.rules) if (packageOfLabel(r.label) === pkg) seeds.add(r.label);
      // Another package may read a file of this one by the file's own label, which none of these rules leads to (a
      // package may only export files), so seed those files too. At the root, whose BUILD.bazel is a full rebuild
      // and whose deletions are routine, only the changed one.
      const changed = fileLabel(change.path, pkg);
      for (const r of graph.rules) {
        if (packageOfLabel(r.label) === pkg) continue;
        for (const input of r.inputs) {
          if (isMainRepoLabel(input) && packageOfLabel(input) === pkg && (pkg !== "" || input === changed)) seeds.add(input);
        }
      }
      continue;
    }
    const label = fileLabel(change.path, pkg);
    if (inputs.has(label)) seeds.add(label);
  }
  return seeds;
}

/** Every rule that is a seed or reaches one through its inputs, transitively. */
function reverseClosure(seeds: Set<string>, graph: Graph): Rule[] {
  const readers = new Map<string, Rule[]>();
  for (const r of graph.rules) {
    for (const input of r.inputs) {
      const list = readers.get(input);
      if (list) list.push(r);
      else readers.set(input, [r]);
    }
  }
  const affected = new Map<string, Rule>();
  for (const r of graph.rules) if (seeds.has(r.label)) affected.set(r.label, r);
  const queue = [...seeds];
  for (let label = queue.pop(); label !== undefined; label = queue.pop()) {
    for (const reader of readers.get(label) ?? []) {
      if (affected.has(reader.label)) continue;
      affected.set(reader.label, reader);
      queue.push(reader.label);
    }
  }
  return [...affected.values()];
}

/** The selection for a change list over a graph; `all` selects every target (a dispatch). */
export function selectTargets(changes: Change[], graph: Graph, options: { all?: boolean } = {}): Selection {
  const trigger = options.all
    ? "every target was asked for (--all)"
    : changes.map((c) => fullRebuildReason(c.path)).find((reason) => reason !== null);
  if (trigger) return split("full", trigger, [], graph.rules);

  const seeds = seedsOf(changes, graph);
  if (seeds.size === 0) return split("none", "no changed path is an input of a Bazel target", [], []);
  const affected = reverseClosure(seeds, graph);
  return split("affected", `${seeds.size} seed(s) reach ${affected.length} target(s)`, sorted(seeds), affected);
}

/** The rules scripts/bazel-lint.sh lints. */
const RUST_RULE = /^rust_(library|binary|test|proc_macro|shared_library|static_library)$/;

/** What the lint covers: everything, the Rust targets the change is in, or nothing. */
export type LintScope = { lint: "everything" | "changed" | "none"; reason: string; targets: string[] };

/** The root files that decide how every target is built and linted. */
const LINT_EVERYTHING_FILES: ReadonlySet<string> = new Set([
  "MODULE.bazel",
  ".bazelversion",
  ".bazelrc",
  ".bazelignore",
  "REPO.bazel",
  "BUILD.bazel",
  "Cargo.lock",
  "Cargo.toml",
  "scripts/bazel-lint.sh",
]);

/**
 * Whether a changed path can change how every target is linted. Narrower than `fullRebuildReason`: a crate's own
 * Cargo.toml is that crate's, and the test runner and the workflow do not change a finding.
 */
const lintsEverything = (path: string) =>
  LINT_EVERYTHING_FILES.has(path) ||
  path.endsWith(".bzl") ||
  path.startsWith("tools/lint-canary/") ||
  (path.startsWith("bazel/") && !path.startsWith("bazel/acceptance/"));

/**
 * The Rust targets a change is in, and nothing that depends on them (operator, 2026-12-27), so a caller that no
 * longer compiles is not seen. TODO(re-enable): lint the reverse dependencies too, see
 * docs/dev/todo/2026-12-27-ci-runs-only-the-rust-lint.md.
 *
 * A target is changed when a changed file is one of its `srcs`, or of the library a unit test is built from. A
 * package whose BUILD.bazel or Cargo.toml changed, or that lost a file, is changed whole. The inputs do not
 * decide: every target of a package holds all the package's files as data.
 */
export function lintScope(changes: Change[], graph: Graph, options: { all?: boolean } = {}): LintScope {
  const trigger = options.all ? "every target was asked for (--all)" : changes.find(({ path }) => lintsEverything(path))?.path;
  if (trigger) return { lint: "everything", reason: trigger, targets: [] };

  const files = new Set<string>();
  const wholePackages = new Set<string>();
  for (const { status, path } of changes) {
    const pkg = packageOf(path, graph.packages);
    if (pkg !== "" && (status === "D" || isBuildFile(path, pkg) || path === `${pkg}/Cargo.toml`)) wholePackages.add(pkg);
    else files.add(fileLabel(path, pkg));
  }
  const rust = graph.rules.filter((r) => RUST_RULE.test(r.kind));
  const changed = new Set(
    rust.filter((r) => wholePackages.has(packageOfLabel(r.label)) || r.sources?.some((source) => files.has(source))).map((r) => r.label),
  );
  const targets = sorted(rust.filter((r) => changed.has(r.label) || (r.crate !== undefined && changed.has(r.crate))).map((r) => r.label));
  return { lint: targets.length > 0 ? "changed" : "none", reason: `the change is in ${targets.length} Rust target(s)`, targets };
}

/** Split selected rules into builds, hermetic tests and non-hermetic tests, leaving `manual` out. */
function split(mode: Selection["mode"], reason: string, seeds: string[], rules: Rule[]): Selection {
  const kept = rules.filter((r) => !isManual(r));
  return {
    mode,
    reason,
    seeds,
    build: sorted(kept.filter((r) => !isTest(r)).map((r) => r.label)),
    test: sorted(kept.filter((r) => isTest(r) && !isNonhermetic(r)).map((r) => r.label)),
    nonhermetic: kept
      .filter((r) => isTest(r) && isNonhermetic(r))
      .flatMap((r) => capabilityTags(r).map((tag) => ({ tag, label: r.label })))
      .sort((a, b) => (a.label < b.label ? -1 : a.label > b.label ? 1 : 0)),
  };
}

/** The selection as a scripts/bazel-acceptance.sh list. */
export function toAcceptanceList(selection: Selection): string {
  const lines = [`# Bazel PR check — ${selection.mode}: ${selection.reason}`];
  for (const label of selection.build) lines.push(`build ${label}`);
  for (const label of selection.test) lines.push(`test ${label}`);
  for (const { tag, label } of selection.nonhermetic) {
    lines.push(tag === "qemu" ? `qemu-test ${label}` : `nonhermetic-test ${tag} ${label}`);
  }
  return `${lines.join("\n")}\n`;
}

/** What the CLI was asked for. */
export type CliArgs = { query: string } & ({ out: string } | { lintOut: string }) & ({ all: true } | { all: false; master: string; head: string });

const USAGE = `usage:
  bun scripts/bazel-affected.ts --master <ref> --head <sha> --query <jsonl> (--out <list> | --lint-out <labels>)
  bun scripts/bazel-affected.ts --all --query <jsonl> (--out <list> | --lint-out <labels>)`;

/** Parse the CLI arguments; throws with the usage text on an unknown, missing or repeated one. */
export function parseCliArgs(argv: readonly string[]): CliArgs {
  const values = new Map<string, string>();
  let all = false;
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === "--all" && !all) {
      all = true;
    } else if (["--master", "--head", "--query", "--out", "--lint-out"].includes(flag) && !values.has(flag) && argv[i + 1] !== undefined) {
      values.set(flag, argv[++i]);
    } else {
      throw new Error(`bazel-affected: unexpected argument '${flag}'\n${USAGE}`);
    }
  }
  const [master, head, query, out, lintOut] = ["--master", "--head", "--query", "--out", "--lint-out"].map((f) => values.get(f));
  if (!query || !out === !lintOut || (all ? master || head : !master || !head)) throw new Error(`bazel-affected: wrong arguments\n${USAGE}`);
  const files = lintOut ? { query, lintOut } : { query, out: out as string };
  return all ? { all, ...files } : { all, master: master as string, head: head as string, ...files };
}

/** `git diff --name-status -z --no-renames` output as changes; every status but A and D is a modification. */
export function parseNameStatus(output: string): Change[] {
  const fields = output.split("\0");
  const changes: Change[] = [];
  for (let i = 0; i + 1 < fields.length; i += 2) {
    const letter = fields[i];
    changes.push({ status: letter === "A" || letter === "D" ? letter : "M", path: fields[i + 1] });
  }
  return changes;
}

if (import.meta.main) {
  let args: CliArgs;
  try {
    args = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(2);
  }
  const root = resolve(import.meta.dir, "..");
  let changes: Change[] = [];
  if (!args.all) {
    // Cumulative, like the build gate's mode classifier: from the merge-base with master to the head.
    const mergeBase = git(["merge-base", args.master, args.head], root).trim();
    changes = parseNameStatus(git(["diff", "--name-status", "-z", "--no-renames", mergeBase, args.head], root));
  }
  const graph = parseQueryJsonl(readFileSync(args.query, "utf8"));
  if ("lintOut" in args) {
    const { lint, reason, targets } = lintScope(changes, graph, { all: args.all });
    const labels = targets.map((label) => `${label}\n`).join("");
    writeFileSync(args.lintOut, labels);
    process.stderr.write(`bazel-affected: lint ${lint} — ${reason}\n${labels}`);
    process.stdout.write(`lint=${lint}\n`);
  } else {
    const selection = selectTargets(changes, graph, { all: args.all });
    const list = toAcceptanceList(selection);
    writeFileSync(args.out, list);
    process.stderr.write(`bazel-affected: ${selection.mode} — ${selection.reason}\n${list}`);
    const count = selection.build.length + selection.test.length + selection.nonhermetic.length;
    process.stdout.write(`mode=${selection.mode}\ntargets=${count}\n`);
  }
}
