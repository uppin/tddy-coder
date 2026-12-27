/**
 * What `cargo --locked` used to refuse: a Cargo.lock that lags the manifests. Bazel does not. crate_universe
 * resolves again what the lock file is missing, in a workspace of its own, and builds with what it picked, so
 * two builds of one commit can differ and nothing says so.
 *
 *   bun scripts/cargo-lock.ts [<root>]   # prints what the lock file is missing, exits 1 on anything
 *
 * It compares each workspace member with its entry, and every entry with the ones it names. It does not
 * resolve: an optional dependency of a third-party crate that a new feature switches on goes unseen.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "./real-git";

type Requirement = string | { version?: string; package?: string; path?: string; git?: string; workspace?: boolean };
type Requirements = Record<string, Requirement>;
type Sections = { dependencies?: Requirements; "dev-dependencies"?: Requirements; "build-dependencies"?: Requirements };
export type Manifest = Sections & {
  package?: { name: string; version?: string | { workspace: true } };
  target?: Record<string, Sections>;
  workspace?: { package?: { version?: string }; dependencies?: Requirements };
};
type Entry = { name: string; version: string; source?: string; dependencies?: string[] };
export type Lock = { package: Entry[] };

const dependenciesOf = (manifest: Manifest) =>
  [manifest, ...Object.values(manifest.target ?? {})].flatMap((sections) =>
    [sections.dependencies, sections["dev-dependencies"], sections["build-dependencies"]].flatMap((section) => Object.entries(section ?? {})),
  );

/** Cargo's requirement as a semver range: a bare version is a caret, a comma is "and". */
const rangeOf = (requirement: string) =>
  requirement
    .split(",")
    .map((part) => part.trim())
    .map((part) => (/^\d/.test(part) && !part.includes("*") ? `^${part}` : part))
    .join(" ");

/** Whether the locked `version` meets cargo's `requirement`. What follows a `+` is a note, not part of the version. */
const meets = (version: string, requirement: string) => Bun.semver.satisfies(version.split("+")[0], rangeOf(requirement));

/** What `lock` is missing, or still holds, for the workspace of `root` and its `members`. */
export function lockGaps(root: Manifest, members: Manifest[], lock: Lock): string[] {
  const inherited = root.workspace?.dependencies ?? {};
  // `serde` when the lock file holds one version of it, `serde 1.0.0` when it holds several.
  const named = (reference: string) => {
    const [name, version] = reference.split(" ");
    return lock.package.filter((entry) => entry.name === name && (!version || entry.version === version));
  };

  const memberEntries: Entry[] = [];
  const gaps = members.flatMap((manifest) => {
    const { name, version } = manifest.package!;
    const expected = typeof version === "string" ? version : root.workspace?.package?.version;
    const entry = lock.package.find((candidate) => candidate.name === name && !candidate.source);
    if (!entry) return [`${name}: has no entry`];
    memberEntries.push(entry);
    const found = entry.version === expected ? [] : [`${name}: is ${expected}, the entry says ${entry.version}`];

    const wanted = new Set<string>();
    for (const [key, written] of dependenciesOf(manifest)) {
      const requirement = typeof written === "object" && written.workspace ? inherited[key] : written;
      const detail = typeof requirement === "string" ? { version: requirement } : (requirement ?? {});
      const dependency = detail.package ?? key;
      wanted.add(dependency);
      const locked = (entry.dependencies ?? []).filter((reference) => reference.split(" ")[0] === dependency).flatMap(named);
      if (locked.length === 0) found.push(`${name}: needs ${dependency}, the entry does not list it`);
      else if (detail.version && !locked.some((candidate) => meets(candidate.version, detail.version!))) {
        found.push(`${name}: needs ${dependency} ${detail.version}, the lock file has ${locked.map((candidate) => candidate.version).join(", ")}`);
      }
    }
    for (const reference of entry.dependencies ?? []) {
      if (!wanted.has(reference.split(" ")[0])) found.push(`${name}: the entry lists ${reference}, the manifest does not`);
    }
    return found;
  });

  // From the members on, every entry an entry names has to be there, and an entry nothing names is left over.
  const reached = new Set(memberEntries);
  for (const entry of reached) {
    for (const reference of entry.dependencies ?? []) {
      const entries = named(reference);
      if (entries.length === 0) gaps.push(`${entry.name}: names ${reference}, which has no entry`);
      for (const next of entries) reached.add(next);
    }
  }
  const leftOver = lock.package.filter((entry) => !reached.has(entry)).map((entry) => `${entry.name} ${entry.version}: nothing needs it`);
  return [...new Set([...gaps, ...leftOver])].sort();
}

/** What the lock file of the repository at `root` is missing. */
export function lockGapsOf(root: string): { members: string[]; gaps: string[] } {
  const parse = <T>(file: string) => Bun.TOML.parse(readFileSync(join(root, file), "utf8")) as T;
  const workspace = parse<Manifest & { workspace: { members: string[] } }>("Cargo.toml");
  const files = git(["ls-files", "--", ...workspace.workspace.members.map((member) => `:(glob)${member}/Cargo.toml`)], root).split("\n").filter(Boolean);
  const members = files.map((file) => parse<Manifest>(file));
  return { members: members.map((member) => member.package!.name), gaps: lockGaps(workspace, members, parse<Lock>("Cargo.lock")) };
}

if (import.meta.main) {
  const { gaps } = lockGapsOf(process.argv[2] ?? process.cwd());
  for (const gap of gaps) console.log(gap);
  if (gaps.length > 0) process.exit(1);
}
