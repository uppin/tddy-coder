/**
 * Whether a change of `Cargo.lock`, the root `Cargo.toml`, the root `BUILD.bazel` or a crate's `Cargo.toml` says
 * something only about crates of this workspace, so that `scripts/bazel-affected.ts` can select what it reaches. The
 * comparison is pure: the files before and after go in, and `narrow`, or the reason to select everything, comes out.
 *
 * It fails closed: a file that is missing or does not parse, and a shape it does not know, select everything.
 *
 * Narrow takes all of:
 *
 *   - `Cargo.lock`: everything but the packages without a `source` is as before, those packages are crates of this
 *     workspace, and a crate whose `Cargo.toml` is as before locks the same third-party crates.
 *   - root `Cargo.toml`: as before, but for `members` and `exclude` of `[workspace]`.
 *   - root `BUILD.bazel`: as before, but for the entries of its lists of our crates.
 *   - what the workspace asks of third-party crates is as before. crate_universe unifies features over the whole
 *     workspace, so a feature one crate newly asks for rebuilds that third-party crate for all of them.
 */

import { dirname, join, normalize } from "node:path";
import { isDeepStrictEqual } from "node:util";
import type { Change } from "./bazel-affected";

/** The text of a file of the repository at one revision; `undefined` when it has none. */
export type Files = (path: string) => string | undefined;

export type Verdict = { narrow: true } | { narrow: false; reason: string };

/** The root files whose lines about crates of this workspace are compared. */
export const WORKSPACE_FILES: ReadonlySet<string> = new Set(["Cargo.lock", "Cargo.toml", "BUILD.bazel"]);

/** Why the change selects everything. */
class Everything extends Error {}
const everything = (reason: string): never => {
  throw new Everything(reason);
};

type Table = Record<string, unknown>;

function table(value: unknown, where: string): Table {
  if (value === undefined) return {};
  if (typeof value !== "object" || value === null || Array.isArray(value)) return everything(`${where} is not a table`);
  return value as Table;
}

function strings(value: unknown, where: string): string[] {
  if (value === undefined) return [];
  if (!Array.isArray(value) || value.some((entry) => typeof entry !== "string")) return everything(`${where} is not a list of names`);
  return value as string[];
}

function textOf(files: Files, path: string, side: string): string {
  return files(path) ?? everything(`${path} is missing ${side} the change`);
}

function toml(files: Files, path: string, side: string): Table {
  const text = textOf(files, path, side);
  try {
    return Bun.TOML.parse(text) as Table;
  } catch (error) {
    return everything(`${path} does not parse ${side} the change: ${(error as Error).message}`);
  }
}

// ---------------------------------------------------------------------------
// The workspace at one revision
// ---------------------------------------------------------------------------

const SECTIONS = { dependencies: "normal", "dev-dependencies": "dev", "build-dependencies": "build" } as const;
type Section = (typeof SECTIONS)[keyof typeof SECTIONS];

/** The keys of a dependency's table that the comparison knows. */
const SPEC_KEYS: ReadonlySet<string> = new Set(["version", "features", "optional", "default-features", "package", "path", "workspace", "registry", "git", "rev", "branch", "tag"]);

type Dependency = {
  /** the name the manifest gives it, which `[features]` entries use */
  key: string;
  section: Section;
  target?: string;
  optional: boolean;
  features: string[];
  defaults: boolean;
} & ({ member: string } | { member?: undefined; crate: string; requirement: string });

type Member = { name: string; manifest: string; text: string; features: Record<string, string[]>; dependencies: Dependency[] };

type Side = { root: Table; lock: Table; members: Map<string, Member> };

function dependency(key: string, value: unknown, section: Section, target: string | undefined, dir: string, root: Table, memberDirs: ReadonlySet<string>, where: string): Dependency {
  let spec: Table = typeof value === "string" ? { version: value } : table(value, `${where}: ${key}`);
  let from = dir;
  if (spec.workspace !== undefined) {
    const inherited = table(table(root.workspace, "Cargo.toml: workspace").dependencies, "Cargo.toml: workspace.dependencies")[key];
    if (inherited === undefined) everything(`${where}: ${key} is not in [workspace.dependencies]`);
    if (Object.keys(spec).some((name) => !["workspace", "features", "optional"].includes(name))) everything(`${where}: ${key} says more than features and optional beside workspace`);
    const base: Table = typeof inherited === "string" ? { version: inherited } : table(inherited, `Cargo.toml: ${key}`);
    spec = { ...base, optional: spec.optional, features: [...strings(base.features, key), ...strings(spec.features, `${where}: ${key}`)] };
    from = "";
  }
  const unknown = Object.keys(spec).find((name) => !SPEC_KEYS.has(name));
  if (unknown) everything(`${where}: ${key} has the key '${unknown}', which the comparison does not know`);
  const common = {
    key,
    section,
    target,
    optional: spec.optional === true,
    features: strings(spec.features, `${where}: ${key}.features`),
    defaults: spec["default-features"] !== false,
  };
  if (typeof spec.path === "string") {
    const member = normalize(join(from, spec.path)).replace(/\/$/, "");
    if (!memberDirs.has(member)) everything(`${where}: ${key} is at ${member}, which is no member of the workspace`);
    return { ...common, member };
  }
  const source = [spec.version, spec.registry, spec.git, spec.rev, spec.branch, spec.tag];
  if (spec.version === undefined && spec.git === undefined) everything(`${where}: ${key} names no version`);
  const crate = typeof spec.package === "string" ? spec.package : key;
  return { ...common, crate, requirement: source.filter((part) => part !== undefined).join(" ") };
}

function member(files: Files, dir: string, side: string, root: Table, memberDirs: ReadonlySet<string>): Member {
  const path = `${dir}/Cargo.toml`;
  const manifest = toml(files, path, side);
  const name = table(manifest.package, `${path}: package`).name;
  if (typeof name !== "string") everything(`${path} has no package name`);
  if (table(manifest.lib, `${path}: lib`)["proc-macro"]) everything(`${path} is a procedural macro, whose dependencies are resolved for the host`);
  const underscored = ["dev_dependencies", "build_dependencies"].find((key) => manifest[key] !== undefined);
  if (underscored) everything(`${path} has [${underscored}], which the comparison does not know`);

  const dependencies: Dependency[] = [];
  const read = (holder: Table, target?: string) => {
    for (const [title, section] of Object.entries(SECTIONS)) {
      for (const [key, value] of Object.entries(table(holder[title], `${path}: ${title}`))) {
        dependencies.push(dependency(key, value, section, target, dir, root, memberDirs, path));
      }
    }
  };
  read(manifest);
  for (const [target, value] of Object.entries(table(manifest.target, `${path}: target`))) {
    const holder = table(value, `${path}: target.${target}`);
    if (Object.keys(holder).some((key) => !(key in SECTIONS))) everything(`${path}: target.${target} holds more than dependencies`);
    read(holder, target);
  }
  const features = Object.fromEntries(
    Object.entries(table(manifest.features, `${path}: features`)).map(([feature, entries]) => [feature, strings(entries, `${path}: features.${feature}`)]),
  );
  return { name: name as string, manifest: path, text: textOf(files, path, side), features, dependencies };
}

function sideOf(files: Files, side: string): Side {
  const root = toml(files, "Cargo.toml", side);
  const lock = toml(files, "Cargo.lock", side);
  if (root.package !== undefined) everything("Cargo.toml has a package of its own");
  const dirs = strings(table(root.workspace, "Cargo.toml: workspace").members, "Cargo.toml: workspace.members");
  if (dirs.length === 0 || dirs.some((dir) => /[*?[]/.test(dir))) everything("Cargo.toml: the members are not a list of directories");
  const memberDirs = new Set(dirs);
  return { root, lock, members: new Map(dirs.map((dir) => [dir, member(files, dir, side, root, memberDirs)])) };
}

// ---------------------------------------------------------------------------
// What the workspace asks of third-party crates
// ---------------------------------------------------------------------------

/** Dependencies of build scripts are resolved apart from the others. */
type Context = "normal" | "build";
type State = { dir: string; context: Context; enabled: Set<string>; active: Set<string>; extra: Map<string, Set<string>> };

/** For each third-party crate, requirement, context and target: what each manifest asks of it. */
type Requests = Map<string, Map<string, Set<string>>>;

const DEFAULTS = "default features";

/**
 * The features of our crates that are on, as cargo resolves them with every member built, and so what each of their
 * dependencies is asked for.
 */
function requestsOf(side: Side): Requests {
  const states = new Map<string, State>();
  let grew = false;
  const add = (set: Set<string>, value: string) => {
    if (set.has(value)) return;
    set.add(value);
    grew = true;
  };
  const stateOf = (dir: string, context: Context) => {
    const key = `${context} ${dir}`;
    let state = states.get(key);
    if (!state) {
      state = { dir, context, enabled: new Set(), active: new Set(), extra: new Map() };
      states.set(key, state);
      grew = true;
    }
    return state;
  };
  const extraOf = (state: State, key: string) => {
    let extra = state.extra.get(key);
    if (!extra) state.extra.set(key, (extra = new Set()));
    return extra;
  };
  const enable = (state: State, feature: string) => {
    const of = side.members.get(state.dir) as Member;
    if (of.features[feature]) add(state.enabled, feature);
    else if (of.dependencies.some((d) => d.key === feature && d.optional)) add(state.active, feature);
    else if (feature !== "default") everything(`${of.manifest} has no feature '${feature}'`);
  };
  const apply = (state: State, entry: string) => {
    const of = side.members.get(state.dir) as Member;
    const declared = (key: string) => {
      const found = of.dependencies.filter((d) => d.key === key);
      if (found.length === 0) everything(`${of.manifest}: the feature entry '${entry}' names no dependency`);
      return found;
    };
    const [, key, weak, feature] = /^([^/?]+)(\?)?\/(.+)$/.exec(entry) ?? [];
    if (entry.startsWith("dep:")) {
      declared(entry.slice(4));
      add(state.active, entry.slice(4));
    } else if (key) {
      const optional = declared(key).some((d) => d.optional);
      add(extraOf(state, key), feature);
      if (optional && !weak) {
        add(state.active, key);
        if (of.features[key]) add(state.enabled, key);
      }
    } else {
      enable(state, entry);
    }
  };
  const on = (state: State, d: Dependency) => (!d.optional || state.active.has(d.key)) && (d.section !== "dev" || state.context === "normal");

  for (const dir of side.members.keys()) enable(stateOf(dir, "normal"), "default");
  do {
    grew = false;
    for (const state of [...states.values()]) {
      const of = side.members.get(state.dir) as Member;
      for (const feature of state.enabled) for (const entry of of.features[feature]) apply(state, entry);
      for (const d of of.dependencies) {
        if (d.member === undefined || !on(state, d)) continue;
        const used = stateOf(d.member, d.section === "build" ? "build" : state.context);
        for (const feature of [...d.features, ...(state.extra.get(d.key) ?? [])]) enable(used, feature);
        if (d.defaults) enable(used, "default");
      }
    }
  } while (grew);

  const requests: Requests = new Map();
  for (const state of states.values()) {
    const of = side.members.get(state.dir) as Member;
    for (const d of of.dependencies) {
      if (d.member !== undefined || !on(state, d)) continue;
      const context = d.section === "build" ? "build" : state.context;
      const key = `${d.crate} "${d.requirement}"${context === "build" ? " for build scripts" : ""}${d.target ? ` for ${d.target}` : ""}`;
      let byManifest = requests.get(key);
      if (!byManifest) requests.set(key, (byManifest = new Map()));
      let asked = byManifest.get(of.manifest);
      if (!asked) byManifest.set(of.manifest, (asked = new Set()));
      for (const feature of [...d.features, ...(state.extra.get(d.key) ?? [])]) asked.add(feature);
      if (d.defaults) asked.add(DEFAULTS);
    }
  }
  return requests;
}

const union = (byManifest: Map<string, Set<string>> | undefined) => new Set([...(byManifest?.values() ?? [])].flatMap((set) => [...set]));
const without = (a: Set<string>, b: Set<string>) => [...a].filter((value) => !b.has(value)).sort();

function compareRequests(before: Requests, after: Requests): void {
  for (const key of [...new Set([...before.keys(), ...after.keys()])].sort()) {
    const [was, is] = [before.get(key), after.get(key)];
    const [had, has] = [union(was), union(is)];
    const added = without(has, had);
    const dropped = without(had, has);
    if (was && is && added.length === 0 && dropped.length === 0) continue;
    const manifests = [...new Set([...(was?.keys() ?? []), ...(is?.keys() ?? [])])]
      .filter((manifest) => !isDeepStrictEqual(was?.get(manifest), is?.get(manifest)))
      .sort();
    const what = !was ? "is newly asked for" : !is ? "is no longer asked for" : `is asked for with [${added.join(", ")}] added and [${dropped.join(", ")}] dropped`;
    everything(`the third-party crate ${key} ${what} (${manifests.join(", ")})`);
  }
}

/**
 * The features of our crates that are asked for one target only. The comparison of the requests does not resolve them
 * per target, so they have to stay as they are.
 */
function targetFeatures(side: Side): string[] {
  return [...side.members.values()]
    .flatMap((of) =>
      of.dependencies.flatMap((d) => {
        if (d.member === undefined || !d.target) return [];
        const through = Object.values(of.features).flat().filter((entry) => entry.startsWith(`${d.key}/`) || entry.startsWith(`${d.key}?/`));
        const asked = [...d.features, ...through].sort();
        if (asked.length === 0) return [];
        return [`${d.target} ${d.section}: ${of.name} asks ${side.members.get(d.member)?.name} for [${asked.join(", ")}]`];
      }),
    )
    .sort();
}

// ---------------------------------------------------------------------------
// The root files
// ---------------------------------------------------------------------------

type Locked = { name: string; version: string; source?: string; dependencies?: string[] };

function lockedOf(lock: Table): Locked[] {
  const packages = lock.package;
  if (!Array.isArray(packages)) return everything("Cargo.lock has no packages");
  return packages as Locked[];
}

function compareLocks(before: Side, after: Side): void {
  const { package: _, ...headerBefore } = before.lock;
  const { package: __, ...headerAfter } = after.lock;
  if (!isDeepStrictEqual(headerBefore, headerAfter)) everything("Cargo.lock changed outside its packages");

  const third = (side: Side) => lockedOf(side.lock).filter((p) => p.source !== undefined);
  const [was, is] = [third(before), third(after)];
  if (!isDeepStrictEqual(was, is)) {
    const differs = (a: Locked[], b: Locked[]) => a.find((p) => !b.some((q) => isDeepStrictEqual(p, q)));
    const found = differs(is, was) ?? differs(was, is);
    everything(`Cargo.lock: the third-party crates changed${found ? `: ${found.name} ${found.version}` : ", in their order"}`);
  }

  const thirdNames = new Set(is.map((p) => p.name));
  const ours = (side: Side) => {
    const names = new Set([...side.members.values()].map((m) => m.name));
    const blocks = lockedOf(side.lock).filter((p) => p.source === undefined);
    const stranger = blocks.find((p) => !names.has(p.name));
    if (stranger) everything(`Cargo.lock: ${stranger.name} has no source and is no member of the workspace`);
    return new Map(blocks.map((p) => [p.name, (p.dependencies ?? []).filter((d) => thirdNames.has(d.split(" ")[0]))]));
  };
  const [lockedBefore, lockedAfter] = [ours(before), ours(after)];
  for (const [dir, of] of after.members) {
    if (before.members.get(dir)?.text !== of.text) continue;
    const [a, b] = [new Set(lockedBefore.get(of.name)), new Set(lockedAfter.get(of.name))];
    const moved = [...without(a, b), ...without(b, a)];
    if (moved.length > 0) everything(`Cargo.lock: ${of.name}, whose Cargo.toml is as before, locks another third-party crate: ${moved.join(", ")}`);
  }
}

function compareRootManifests(before: Table, after: Table): void {
  const rest = (root: Table) => {
    const { members: _, exclude: __, ...workspace } = table(root.workspace, "Cargo.toml: workspace");
    return { ...root, workspace };
  };
  const [was, is] = [rest(before), rest(after)] as Table[];
  const key = [...new Set([...Object.keys(was), ...Object.keys(is)])].find((name) => !isDeepStrictEqual(was[name], is[name]));
  if (key) everything(`Cargo.toml: [${key}] changed, beyond the members of the workspace`);
}

/** A list of the root `BUILD.bazel` that names our crates: the line it starts with, and the form of its entries. */
const CRATE_LISTS = [
  { opens: /^_ON_BAZEL = \[$/, entry: /^ *"[a-z0-9][a-z0-9_/-]*",$/ },
  { opens: /^FLAT_DEPENDENCY_PACKAGES = _ON_BAZEL \+ \[$/, entry: /^ *"[a-z0-9][a-z0-9_/-]*",$/ },
];
const CARGO_FILES_ENTRY = /^ *"\/\/packages\/[A-Za-z0-9_/-]+:[A-Za-z0-9_-]+-cargo-files",$/;

/** The lines of the root `BUILD.bazel` that are not an entry of a list of our crates. */
function otherLines(text: string): string[] {
  let entry: RegExp | undefined;
  let inCargoFiles = false;
  return text.split("\n").filter((line) => {
    if (line === '    name = "workspace-cargo-files",') inCargoFiles = true;
    else if (line === ")") inCargoFiles = false;
    const opened = CRATE_LISTS.find((list) => list.opens.test(line))?.entry ?? (inCargoFiles && line === "    srcs = [" ? CARGO_FILES_ENTRY : undefined);
    if (opened) entry = opened;
    else if (/^ *\]/.test(line)) entry = undefined;
    else if (entry?.test(line)) return false;
    return true;
  });
}

function compareBuildFiles(before: string, after: string): void {
  const [was, is] = [otherLines(before), otherLines(after)];
  if (isDeepStrictEqual(was, is)) return;
  const at = is.findIndex((line, i) => line !== was[i]);
  const line = at >= 0 ? is[at] : was[is.length];
  everything(`BUILD.bazel: more than the lists of our crates changed, at '${line.trim()}'`);
}

// ---------------------------------------------------------------------------

/**
 * The verdict on a change. A change of none of `WORKSPACE_FILES` and of no `Cargo.toml` is narrow without a look. A
 * crate's own `Cargo.toml` is looked at too: it can ask for a third-party feature with `Cargo.lock` as it was.
 */
export function workspaceLines(changes: Change[], before: Files, after: Files): Verdict {
  if (!changes.some(({ path }) => WORKSPACE_FILES.has(path) || path.endsWith("/Cargo.toml"))) return { narrow: true };
  try {
    const [was, is] = [sideOf(before, "before"), sideOf(after, "after")];
    compareRootManifests(was.root, is.root);
    compareBuildFiles(textOf(before, "BUILD.bazel", "before"), textOf(after, "BUILD.bazel", "after"));
    compareLocks(was, is);
    compareRequests(requestsOf(was), requestsOf(is));
    const [asked, asks] = [targetFeatures(was), targetFeatures(is)];
    if (!isDeepStrictEqual(asked, asks)) {
      const found = asks.find((line) => !asked.includes(line)) ?? asked.find((line) => !asks.includes(line));
      everything(`features of our crates that are asked for one target changed: ${found}`);
    }
    return { narrow: true };
  } catch (error) {
    // Anything else that goes wrong is a shape the comparison does not know.
    return { narrow: false, reason: error instanceof Everything ? error.message : `the workspace files cannot be compared: ${(error as Error).message}` };
  }
}
