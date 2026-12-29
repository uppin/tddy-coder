/**
 * The changed Rust code of a diff, over the Bazel graph: what `scripts/bazel-changed.ts` builds, lints, tests and links
 * for the checks of .github/workflows/bazel.yml, and what `scripts/release-scope.ts` decides from.
 *
 * The graph is one `bazel query //... --output=streamed_jsonproto`; what depends on a change is computed
 * here, so the selection is a pure function testable without git, GitHub or Bazel.
 *
 * CLI (the job `Compile changed Rust code`):
 *
 *   bun scripts/bazel-affected.ts --master <ref> --head <sha> --query <jsonl> --changed-out <dir>
 *   bun scripts/bazel-affected.ts --all --query <jsonl> --changed-out <dir>
 *
 * writes `build.txt`, `check.txt`, `tests.txt`, `link.txt`, `host-tests.txt` and `livekit-tests.txt` into <dir>, one label a line, and
 * prints `scope=<everything|changed|none>`, the line the workflow appends to $GITHUB_OUTPUT.
 *
 * `Cargo.lock` and the root `Cargo.toml` and `BUILD.bazel` select every target, unless `scripts/workspace-lines.ts`
 * finds that they say something only about crates of this workspace.
 */

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { filesAt, git } from "./real-git";
import { type Verdict, WORKSPACE_FILES, workspaceLines } from "./workspace-lines";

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
};

export type Graph = {
  rules: Rule[];
  /** the main repository's packages, as paths (`packages/tddy-core`, `""` for the root) */
  packages: string[];
};

/**
 * The rules of the web packages and the programs they run: `bazel/web.bzl`, `bazel/web-bundle-driver.mjs`. No Rust
 * target uses them, which a test keeps true, and the web checks build every web target on every change.
 */
const isWebRule = (path: string) => /^bazel\/web([-_][^/]*)?\.(bzl|mjs)$/.test(path);

/** The fields of one `streamed_jsonproto` line this script reads. */
type QueryLine = {
  type?: string;
  rule?: {
    name?: string;
    ruleClass?: string;
    attribute?: Array<{ name?: string; stringListValue?: string[] }>;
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
    rules.push({
      label: rule.name,
      kind: rule.ruleClass ?? "",
      tags: rule.attribute?.find((a) => a.name === "tags")?.stringListValue ?? [],
      inputs: rule.ruleInput ?? [],
      sources: rule.attribute?.find((a) => a.name === "srcs")?.stringListValue ?? [],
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

const isTest = (rule: Rule) => rule.kind.endsWith("_test");
const isManual = (rule: Rule) => rule.tags.includes("manual");
const sorted = (values: Iterable<string>) => [...values].sort();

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

/** The rules that hold Rust code, which are the ones the lint reads. */
const RUST_LIBRARY = /^rust_(library|proc_macro|shared_library|static_library)$/;
const RUST_RULE = /^rust_(library|binary|test|proc_macro|shared_library|static_library)$/;

/** An npm package in the `node_modules` of the root or of a web package; its rules take no tags. */
const NPM_LINK = /:(\.aspect_rules_js\/)?node_modules(\/|$)/;

/** A target of a web package (bazel/web.bzl), which the Rust checks leave out. */
const isWeb = (rule: Rule) => rule.tags.includes("web") || NPM_LINK.test(rule.label);

/**
 * The rules whose inputs reach a target tagged `web`, transitively. The Rust checks leave these out
 * as well: a target that needs the web bundle cannot be built by a check that builds no bundle and
 * downloads no npm packages, and the bundle's inputs would pull the whole npm graph into their
 * cache. Today that is the production desktop app, which embeds //packages/tddy-web:dist; the
 * development targets of the same crate need no bundle and stay selected.
 */
function webDependents(graph: Graph): ReadonlySet<string> {
  const seeds = new Set(graph.rules.filter((r) => r.tags.includes("web")).map((r) => r.label));
  return new Set(reverseClosure(seeds, graph).map((r) => r.label));
}

/** The changed Rust code and what depends on it: what to build, lint, run and link. */
export type ChangedScope = {
  scope: "everything" | "changed" | "none";
  reason: string;
  /** what is prepared first: the other three lists and every library of this repository they use, down to the programs the tests start */
  build: string[];
  /** linted: the changed code, and nothing that depends on it; of the `manual` targets only the production code */
  check: string[];
  /** the tests that run, of the changed code and of what depends on it, without the ones that need something of the host */
  tests: string[];
  /** the programs and host tests that depend on the changed code: linked, because nothing else shows that they still compile */
  link: string[];
  /** the tests that run with the host's tools, of the changed code and of what depends on it */
  "host-tests": string[];
  /** the tests that run against a LiveKit server, of the changed code and of what depends on it */
  "livekit-tests": string[];
};

/** The capabilities of a host that the job `Test changed Rust code with host tools` offers: `--config=<tag>` of .bazelrc. */
export const HOST_CAPABILITIES = ["host-tools", "host-root", "cgroups"];
/** A test with one of these also needs something that job does not offer: a server, a guest, the web toolchain. */
const NOT_OFFERED = ["livekit", "qemu", "web", "web-rust"];
/**
 * A `livekit` test with one of these is not for the job `Test changed Rust code with LiveKit`, which offers a server and
 * nothing else. The check `E2E tests` runs the `e2e` rigs.
 */
const NOT_WITH_A_SERVER = ["qemu", "web", "web-rust", "e2e", ...HOST_CAPABILITIES];

/** The root files that decide how every target is built and linted. */
const EVERYTHING_FILES: ReadonlySet<string> = new Set([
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
 * Whether a changed path can change how every target builds, tests or lints. A crate's own Cargo.toml is that crate's,
 * and the workflow changes no result.
 */
const changesEverything = (path: string) =>
  !isWebRule(path) &&
  (EVERYTHING_FILES.has(path) ||
    path.endsWith(".bzl") ||
    path.startsWith("tools/lint-canary/") ||
    (path.startsWith("bazel/") && !path.startsWith("bazel/acceptance/")));

const isRust = (rule: Rule) => RUST_RULE.test(rule.kind);

/** The labels a test names when it reads the whole workspace. */
const WORKSPACE_INPUTS: ReadonlySet<string> = new Set(["//:workspace-cargo-files", "//:Cargo.lock", "//:Cargo.toml"]);

/**
 * The tests that are not Rust, such as //tools/flat-dependencies:guard_test. They read the dependencies between the
 * targets of every package and name no file of the one that changed.
 */
const graphReaders = (graph: Graph) => graph.rules.filter((r) => isTest(r) && !isRust(r));

/** What runs when the lines of the root files about crates of this workspace changed: every test of the whole workspace. */
function workspaceReaders(graph: Graph): Rule[] {
  const reading = reverseClosure(new Set(WORKSPACE_INPUTS), graph);
  return [...reading.filter((r) => isTest(r) && isRust(r)), ...graphReaders(graph)];
}

/** Whether a change can alter what the targets of a Rust package depend on: its BUILD.bazel or Cargo.toml. */
function changesDependencies(changes: Change[], graph: Graph): boolean {
  const packages = changes.filter(({ path }) => /\/(BUILD\.bazel|Cargo\.toml)$/.test(path)).map(({ path }) => packageOf(path, graph.packages));
  return packages.length > 0 && graph.rules.some((r) => isRust(r) && packages.includes(packageOfLabel(r.label)));
}

/** A group that holds a whole crate, for the tests that read it. */
const isCargoFiles = (rule: Rule) => rule.label.endsWith("-cargo-files");

/** Targets that fail on purpose. */
const isCanary = (rule: Rule) => /^\/\/tools\/lint-canary:/.test(rule.label);

/** A file that is in no program of its package, although every target of the package holds it as data. Code in `src/` compiles texts in. */
const isInNoProgram = (path: string, pkg: string) => {
  const file = pkg === "" ? path : path.slice(pkg.length + 1);
  return /^(tests|docs|examples|benches)\//.test(file) || (file.endsWith(".md") && !file.startsWith("src/"));
};

/**
 * The Rust code a change is in, and every Rust target that depends on it, however indirectly: a caller, its tests, and
 * the e2e rigs that start a program with the change in it. What depends on the change is built and tested, not linted.
 *
 * What depends on it follows from the changed targets, not from the changed files. A test that only reads a crate's
 * files, such as a check of the whole workspace, does not depend on the crate. It runs when the root files change. The
 * tests of the dependencies between targets also run when a crate's BUILD.bazel or Cargo.toml changes.
 *
 * `workspace` is the verdict of `workspaceLines` on the change. Without one, the root files select everything.
 */
export function changedScope(changes: Change[], graph: Graph, options: { all?: boolean; workspace?: Verdict } = {}): ChangedScope {
  const { all, workspace } = options;
  const compared = (path: string) => workspace?.narrow === true && WORKSPACE_FILES.has(path);
  const trigger = all
    ? "every target was asked for (--all)"
    : workspace?.narrow === false
      ? workspace.reason
      : changes.find(({ path }) => changesEverything(path) && !compared(path))?.path;
  if (trigger) return scopeOf("everything", trigger, graph.rules, graph);

  const selected = changedRules(changes, graph).filter(isRust);
  const inPrograms = changes.filter(({ path }) => !isInNoProgram(path, packageOf(path, graph.packages)));
  const used = changedRules(inPrograms, graph).filter((r) => !isTest(r));
  const dependents = reverseClosure(new Set(used.map((r) => r.label)), graph).filter((r) => isRust(r) && !selected.includes(r));
  const packages = new Set(selected.map((r) => packageOfLabel(r.label)));
  const elsewhere = dependents.length > 0 ? `, and ${dependents.length} target(s) elsewhere depend on it` : "";
  const rootLines = changes.some(({ path }) => compared(path));
  const reading = rootLines ? workspaceReaders(graph) : changesDependencies(changes, graph) ? graphReaders(graph) : [];
  const readers = reading.filter((r) => !selected.includes(r));
  const whole = rootLines ? ", and the root files say something only about crates of this workspace, so what reads the whole workspace runs" : "";
  return scopeOf("changed", `the change is in ${packages.size} package(s)${elsewhere}${whole}`, selected, graph, [...dependents, ...readers]);
}

/**
 * The rules a change is in: Rust targets, and what generates code from a changed file.
 *
 * A target is changed when a changed file is one of its `srcs`. A changed test is selected alone. When production
 * code changed, its whole package is, because the package's tests are that code's tests. So is a package whose
 * BUILD.bazel or Cargo.toml changed or that lost a file.
 *
 * A changed file that no Rust target compiles, whatever it is called, changes every target that reads it: a prompt
 * compiled in with `include_str!`, a `.proto`, a fixture, the `install` script. For a Rust source the inputs do not
 * decide, because every target of a package holds all the package's files as data.
 */
function changedRules(changes: Change[], graph: Graph): Rule[] {
  const files = new Set<string>();
  const packages = new Set<string>();
  for (const { status, path } of changes) {
    const pkg = packageOf(path, graph.packages);
    if (pkg !== "" && (status === "D" || isBuildFile(path, pkg) || path === `${pkg}/Cargo.toml`)) packages.add(pkg);
    else files.add(fileLabel(path, pkg));
  }
  const rust = graph.rules.filter(isRust);
  const read = readFilesOf(files, rust, graph);
  const reads = (r: Rule) => !isCargoFiles(r) && r.inputs.some((input) => read.has(input));
  const changed = new Set(graph.rules.filter((r) => reads(r) || (isRust(r) && r.sources?.some((source) => files.has(source)))));
  for (const r of changed) if (isRust(r) && !isTest(r)) packages.add(packageOfLabel(r.label));
  return graph.rules.filter((r) => changed.has(r) || (isRust(r) && packages.has(packageOfLabel(r.label))));
}

/**
 * Those of `files` that no Rust target compiles, and the groups that hold them. Not the `-cargo-files` groups: each
 * holds a whole crate, so its readers are what depends on that crate.
 */
function readFilesOf(files: ReadonlySet<string>, rust: Rule[], graph: Graph): Set<string> {
  const compiled = new Set(rust.flatMap((r) => r.sources ?? []));
  const read = new Set([...files].filter((file) => !compiled.has(file)));
  const groups = graph.rules.filter((r) => r.kind === "filegroup" && !isCargoFiles(r));
  return new Set([...read, ...groups.filter((r) => r.inputs.some((input) => read.has(input))).map((r) => r.label)]);
}

/** The scope of the changed `rules` and of the `dependents` they have elsewhere. */
function scopeOf(scope: "everything" | "changed", reason: string, rules: Rule[], graph: Graph, dependents: Rule[] = []): ChangedScope {
  const needsBundle = webDependents(graph);
  const real = rules.filter((r) => !isCanary(r) && !isWeb(r) && !needsBundle.has(r.label));
  const built = real.filter((r) => !isManual(r));
  const linted = real.filter((r) => isManual(r) && !isTest(r) && isRust(r));
  const checked = [...built, ...linted];
  const using = dependents.filter((r) => !isCanary(r) && !isManual(r) && !needsBundle.has(r.label));
  const runs = (r: Rule) => isTest(r) && !r.tags.includes("external");
  const run = [...built, ...using].filter(runs);
  const link = using.filter((r) => !runs(r) && !RUST_LIBRARY.test(r.kind));
  /** The `external` tests with one of the tags `needs` and none of `not`. */
  const external = (needs: string[], not: string[]) =>
    [...built, ...using].filter(
      (r) => isTest(r) && r.tags.includes("external") && r.tags.some((tag) => needs.includes(tag)) && !r.tags.some((tag) => not.includes(tag)),
    );
  const all = [...checked, ...run, ...link];
  return {
    scope: all.length > 0 ? scope : "none",
    reason,
    build: labelsOf([...librariesOf(all, graph), ...all]),
    check: labelsOf(checked),
    tests: labelsOf(run),
    link: labelsOf(link),
    "host-tests": labelsOf(external(HOST_CAPABILITIES, NOT_OFFERED)),
    "livekit-tests": labelsOf(external(["livekit"], NOT_WITH_A_SERVER)),
  };
}

/** The labels of `rules`, each once, sorted. */
const labelsOf = (rules: Rule[]) => sorted(new Set(rules.map((r) => r.label)));

/** The libraries of this repository among `rules` and everything they use. */
function librariesOf(rules: Rule[], graph: Graph): Rule[] {
  const byLabel = new Map(graph.rules.map((r) => [r.label, r]));
  const used = new Set(rules);
  // A Set hands out what is added while it is walked.
  for (const r of used) {
    for (const input of r.inputs) {
      const next = byLabel.get(input);
      if (next) used.add(next);
    }
  }
  return [...used].filter((r) => RUST_LIBRARY.test(r.kind));
}

/** What the CLI was asked for. */
export type CliArgs = { query: string; changedOut: string } & ({ all: true } | { all: false; master: string; head: string });

const USAGE = `usage:
  bun scripts/bazel-affected.ts --master <ref> --head <sha> --query <jsonl> --changed-out <dir>
  bun scripts/bazel-affected.ts --all --query <jsonl> --changed-out <dir>`;

/** Parse the CLI arguments; throws with the usage text on an unknown, missing or repeated one. */
export function parseCliArgs(argv: readonly string[]): CliArgs {
  const values = new Map<string, string>();
  let all = false;
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === "--all" && !all) {
      all = true;
    } else if (["--master", "--head", "--query", "--changed-out"].includes(flag) && !values.has(flag) && argv[i + 1] !== undefined) {
      values.set(flag, argv[++i]);
    } else {
      throw new Error(`bazel-affected: unexpected argument '${flag}'\n${USAGE}`);
    }
  }
  const [master, head, query, changedOut] = ["--master", "--head", "--query", "--changed-out"].map((f) => values.get(f));
  if (!query || !changedOut || (all ? master || head : !master || !head)) throw new Error(`bazel-affected: wrong arguments\n${USAGE}`);
  return all ? { all, query, changedOut } : { all, master: master as string, head: head as string, query, changedOut };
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
  let workspace: Verdict | undefined;
  if (!args.all) {
    // Cumulative, like the build gate's mode classifier: from the merge-base with master to the head.
    const mergeBase = git(["merge-base", args.master, args.head], root).trim();
    changes = parseNameStatus(git(["diff", "--name-status", "-z", "--no-renames", mergeBase, args.head], root));
    workspace = workspaceLines(changes, filesAt(mergeBase, root), filesAt(args.head, root));
  }
  const graph = parseQueryJsonl(readFileSync(args.query, "utf8"));
  const { scope, reason, ...lists } = changedScope(changes, graph, { all: args.all, workspace });
  mkdirSync(args.changedOut, { recursive: true });
  for (const [name, labels] of Object.entries(lists)) {
    writeFileSync(join(args.changedOut, `${name}.txt`), labels.map((label) => `${label}\n`).join(""));
  }
  const { build, check, tests, link, "host-tests": hostTests, "livekit-tests": liveKitTests } = lists;
  process.stderr.write(
    `bazel-affected: ${scope} — ${reason}: ${build.length} to build, ${check.length} to lint, ${tests.length} test(s) to run, ${link.length} to link, ${hostTests.length} test(s) to run with host tools, ${liveKitTests.length} with a LiveKit server\n`,
  );
  if (scope === "changed") process.stderr.write(check.map((label) => `  ${label}\n`).join(""));
  process.stdout.write(`scope=${scope}\n`);
}
