/**
 * Deals the Cypress component specs to groups. One group is one Bazel test: it starts Vite and the
 * browser once, so a group holds several specs, and never specs of two packages. The end-to-end specs
 * of the built Storybook are one further group, which the same shards run.
 */

import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { git } from "./real-git";
import { affectedPackages, COMPONENT_TEST_INPUTS, GLOBAL_INPUTS, readWorkspace } from "./web-workspace";

/** Specs of one package that run in one Cypress process. */
export type SpecGroup = {
  package: string;
  index: number;
  specs: string[];
  /** The Bazel target's name, when it is not `component-<index>`. */
  target?: string;
  /** Packages beside its own whose change the group must run for. */
  alsoBuiltFrom?: string[];
};

/**
 * The end-to-end specs that run against the built Storybook, `//packages/tddy-web:storybook-specs`
 * (`tddy_storybook_specs` in that package's BUILD.bazel, which names the same specs).
 */
export const STORYBOOK_SPECS: SpecGroup = {
  package: "tddy-web",
  index: 0,
  target: "storybook-specs",
  alsoBuiltFrom: ["tddy-storybook"],
  specs: ["storybook", "terminal-scroll-modes-stories", "terminal-stories", "terminal-view-cap-stories"].map(
    (name) => `packages/tddy-web/cypress/e2e/${name}.cy.ts`,
  ),
};

/** How many specs one group runs. The same number cuts the groups in bazel/web.bzl. */
export const GROUP_SIZE = 10;

/** Specs that start a Rust program, so they are not in the plain cluster. */
export const NEEDS_RUST = ["tddy-livekit-rpc-web"];

/** The groups of `specs`, given as paths from the repository root. */
export function componentTestGroups(specs: string[]): SpecGroup[] {
  const sorted = [...specs].sort();
  const groups: SpecGroup[] = [];
  const indices = new Map<string, number>();
  for (const spec of sorted) {
    const pkg = spec.split("/")[1];
    if (pkg === undefined) throw new Error(`web-component-groups: "${spec}" is not under packages/<name>/`);
    let index = indices.get(pkg) ?? 1;
    let group = groups[groups.length - 1];
    if (group === undefined || group.package !== pkg || group.specs.length >= GROUP_SIZE) {
      group = { package: pkg, index, specs: [] };
      indices.set(pkg, index + 1);
      groups.push(group);
    }
    group.specs.push(spec);
  }
  return groups;
}

/** How many jobs `Web test shard` run the groups. */
export const COMPONENT_SHARDS = 4;

/** The groups of each shard: every group in one of them, and about as many specs in each. */
export function dealToShards(groups: SpecGroup[], shards = COMPONENT_SHARDS): SpecGroup[][] {
  if (shards < 1) throw new Error(`web-component-groups: ${shards} shards is not a valid number`);
  const dealt: SpecGroup[][] = Array.from({ length: shards }, () => []);
  const sizes = Array.from({ length: shards }, () => 0);
  for (const group of [...groups].sort(byPackage)) {
    // The emptiest shard wins; a tie goes to the lowest number, so the deal is deterministic.
    const shard = sizes.indexOf(Math.min(...sizes));
    dealt[shard].push(group);
    sizes[shard] += group.specs.length;
  }
  return dealt;
}

/** The groups of one package, before the ones of the next; equal packages keep their index order. */
function byPackage(a: SpecGroup, b: SpecGroup): number {
  return a.package === b.package ? a.index - b.index : a.package < b.package ? -1 : 1;
}

/**
 * The numbers, from 1, of the shards that hold a group of an affected package. A pull request starts
 * these and no other: one that reaches no web package starts none.
 */
export function shardsToRun(groups: SpecGroup[], affected: ReadonlySet<string>, shards = COMPONENT_SHARDS): number[] {
  const dealt = dealToShards(groups, shards);
  const run: number[] = [];
  dealt.forEach((held, shard) => {
    if (held.some((group) => [group.package, ...(group.alsoBuiltFrom ?? [])].some((name) => affected.has(name)))) run.push(shard + 1);
  });
  return run;
}

/** Every group the shards of `Web tests` run: the component groups of the plain cluster and the Storybook specs. */
export function shardGroups(root: string): SpecGroup[] {
  return [...componentTestGroups(componentSpecs(root)), STORYBOOK_SPECS];
}

/** The component spec paths, from the repository root, that the plain cluster runs, sorted. */
export function componentSpecs(root: string): string[] {
  const specs: string[] = [];
  for (const entry of readdirSync(join(root, "packages"))) {
    if (NEEDS_RUST.includes(entry)) continue;
    const dir = join(root, "packages", entry, "cypress", "component");
    if (!existsSync(dir)) continue;
    const walk = (sub: string) => {
      for (const name of readdirSync(sub)) {
        const path = join(sub, name);
        if (statSync(path).isDirectory()) walk(path);
        else if (/\.cy\.tsx?$/.test(name)) specs.push(join("packages", entry, "cypress", "component", sub.slice(dir.length + 1), name));
      }
    };
    walk(dir);
  }
  return specs.sort();
}

function changedFiles(root: string, base: string, head: string): string[] {
  return git(["diff", "--name-only", "--no-renames", `${base}...${head}`], root)
    .split("\n")
    .filter((line) => line.length > 0);
}

/**
 * The shards a change starts.
 *
 *   bun scripts/web-component-groups.ts plan --base <sha> --head <sha>
 *   bun scripts/web-component-groups.ts plan --all
 *
 * prints `shards=[1, 3]`, the line the plan job of `Web test shard` puts in $GITHUB_OUTPUT.
 */
export function plan(argv: readonly string[], root: string): string {
  const values = new Map<string, string>();
  let all = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--all") all = true;
    else if (["--base", "--head"].includes(argv[i]) && argv[i + 1] !== undefined) values.set(argv[i], argv[++i]);
    else throw new Error(`web-component-groups: unexpected argument "${argv[i] ?? ""}"\nusage: plan (--all | --base <sha> --head <sha>)`);
  }
  if (!all && (values.get("--base") === undefined || values.get("--head") === undefined)) {
    throw new Error("web-component-groups: plan needs --base and --head unless --all is given");
  }

  const workspace = readWorkspace(root);
  const affected = all
    ? new Set(workspace.packages.map((pkg) => pkg.name))
    : affectedPackages(changedFiles(root, values.get("--base")!, values.get("--head")!), workspace, [...GLOBAL_INPUTS, ...COMPONENT_TEST_INPUTS]);
  const groups = shardGroups(root);
  return `shards=[${shardsToRun(groups, affected).join(", ")}]`;
}

/**
 * The Bazel test targets of one shard, one per line, for the job that runs them.
 *
 *   bun scripts/web-component-groups.ts targets --shard <number>
 */
export function targets(argv: readonly string[], root: string): string {
  const values = new Map<string, string>();
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--shard" && argv[i + 1] !== undefined) values.set(argv[i], argv[++i]);
    else throw new Error("web-component-groups: usage: targets --shard <number>");
  }
  const shard = Number(values.get("--shard"));
  if (!Number.isInteger(shard) || shard < 1 || shard > COMPONENT_SHARDS) {
    throw new Error(`web-component-groups: --shard must be a number from 1 to ${COMPONENT_SHARDS}`);
  }

  const dealt = dealToShards(shardGroups(root))[shard - 1];
  return dealt.map((group) => `//packages/${group.package}:${group.target ?? `component-${group.index}`}`).join("\n");
}

if (import.meta.main) {
  const [command, ...rest] = process.argv.slice(2);
  const root = import.meta.dir + "/..";
  if (command === "plan") process.stdout.write(`${plan(rest, root)}\n`);
  else if (command === "targets") process.stdout.write(`${targets(rest, root)}\n`);
  else throw new Error(`web-component-groups: unknown command "${command ?? ""}" (plan | targets)`);
}
