/**
 * Derives `pnpm-lock.yaml`, the lock Bazel reads, from `bun.lock`, and checks that the two agree.
 * `bun.lock` decides the versions, because `bun install` is what developers run.
 *
 *   bun scripts/web-lockfile.ts write    derive it again, after a change of `bun.lock`
 *   bun scripts/web-lockfile.ts check    fail when it is out of date; downloads nothing
 *
 * `write` runs pnpm in a temporary copy of the manifests, with an override for every version
 * `bun.lock` holds: `react` is the version at the top of the tree, `a@1.0.0>b` the one `a` got. So
 * pnpm has nothing left to choose, a tag such as `latest` included.
 *
 * It refuses when an npm package has an install script that `scripts/web-install-scripts.json` does
 * not list. A package cannot enter the lock without `write`, so a new one is found here.
 *
 * Two kinds of entry are only in `bun.lock`. Packages that lie inside the archive of another one have
 * no entry in a pnpm lock. And bun installs a second version for a peer dependency where pnpm gives
 * the package the one its user has. Neither is a disagreement.
 */
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";

const ROOT = join(import.meta.dir, "..");
const PNPM = "pnpm@10.34.10";
const INSTALL_SCRIPTS = ["preinstall", "install", "postinstall"];

/** An installed npm package, as far as its `package.json` tells. */
export type InstalledPackage = { name: string; scripts?: Record<string, string> };

/** A package of `bun.lock`, at the place in the tree that `path` names: `["a", "b"]` is the `b` of `a`. */
type Placed = { path: string[]; name: string; version: string; bundled: boolean };

/** `a/@scope/b` → `["a", "@scope/b"]` */
const pathOf = (key: string) => key.match(/@[^/]+\/[^/]+|[^/]+/g) ?? [];

/** Every package of `bun.lock`, the workspace's own included, by its key. */
function placedIn(bunLock: string): Map<string, Placed> {
  const { packages } = Bun.JSONC.parse(bunLock) as { packages: Record<string, unknown[]> };
  return new Map(
    Object.entries(packages).map(([key, [resolved, ...rest]]) => {
      const [name, version] = nameAndVersion(String(resolved));
      const about = (rest.find((field) => typeof field === "object" && field !== null) ?? {}) as { bundled?: boolean };
      return [key, { path: pathOf(key), name, version, bundled: about.bundled === true }];
    }),
  );
}

/** `@scope/a@1.0.0` → `["@scope/a", "1.0.0"]` */
function nameAndVersion(resolved: string): [string, string] {
  const at = resolved.lastIndexOf("@");
  return [resolved.slice(0, at), resolved.slice(at + 1)];
}

const isWorkspacePackage = (placed: Placed) => placed.version.startsWith("workspace:");

/** The `packages` of a pnpm lock, by `name@version`. */
type PnpmPackages = Record<string, { peerDependencies?: Record<string, string> }>;

/** Whether `placed` is, or lies below, a second version that bun installed for a peer dependency of its user. */
const isForAPeer = (placed: Placed, all: Map<string, Placed>, packages: PnpmPackages) =>
  placed.path.some((name, depth) => {
    const user = all.get(placed.path.slice(0, depth).join("/"));
    return user !== undefined && name in (packages[`${user.name}@${user.version}`]?.peerDependencies ?? {});
  });

/** `name` → its versions, of `name@version` pairs. */
function versionsByName(packages: Iterable<[string, string]>): Map<string, Set<string>> {
  const versions = new Map<string, Set<string>>();
  for (const [name, version] of packages) versions.set(name, (versions.get(name) ?? new Set()).add(version));
  return versions;
}

/** One line for each package on whose version the two locks differ; empty when they agree. */
export function lockDisagreements(bunLock: string, pnpmLock: string): string[] {
  const all = placedIn(bunLock);
  const npm = [...all.values()].filter((placed) => !isWorkspacePackage(placed));
  const { packages } = Bun.YAML.parse(pnpmLock) as { packages: PnpmPackages };
  const inBun = versionsByName(npm.map(({ name, version }) => [name, version]));
  const expected = versionsByName(npm.filter((p) => !p.bundled && !isForAPeer(p, all, packages)).map(({ name, version }) => [name, version]));
  const inPnpm = versionsByName(Object.keys(packages).map(nameAndVersion));

  const names = [...new Set([...expected.keys(), ...inPnpm.keys()])].sort();
  return names.flatMap((name) => {
    const missing = [...(expected.get(name) ?? [])].filter((version) => !inPnpm.get(name)?.has(version));
    const unknown = [...(inPnpm.get(name) ?? [])].filter((version) => !inBun.get(name)?.has(version));
    if (missing.length === 1 && unknown.length === 1) return [`${name}: bun.lock has ${missing[0]}, pnpm-lock.yaml has ${unknown[0]}`];
    return [
      ...missing.map((version) => `${name}: ${version} is only in bun.lock`),
      ...unknown.map((version) => `${name}: ${version} is only in pnpm-lock.yaml`),
    ];
  });
}

/** `lock` without the download addresses, which name the registry of the host that derived it. */
export function withoutRegistryAddresses(lock: string): string {
  return lock.replace(/, tarball: [^,}]+/g, "");
}

/** The installed packages npm would run a script for, less those `listed` with how they are covered. */
export function unlistedInstallScripts(installed: InstalledPackage[], listed: Record<string, string>): string[] {
  const names = installed.filter(({ scripts }) => INSTALL_SCRIPTS.some((script) => scripts?.[script])).map(({ name }) => name);
  return [...new Set(names)].filter((name) => !(name in listed)).sort();
}

/** pnpm's `overrides` that give every package the version `bun.lock` gave it at that place. */
function overridesOf(bunLock: string): Record<string, string> {
  const all = placedIn(bunLock);
  const overrides: Record<string, string> = {};
  for (const placed of all.values()) {
    if (isWorkspacePackage(placed) || placed.bundled) continue;
    const alias = placed.path.at(-1) as string;
    const version = alias === placed.name ? placed.version : `npm:${placed.name}@${placed.version}`;
    if (placed.path.length === 1) {
      overrides[alias] = version;
      continue;
    }
    const parent = all.get(placed.path.slice(0, -1).join("/"));
    const parentName = placed.path.at(-2) as string;
    overrides[`${parent && !isWorkspacePackage(parent) ? `${parentName}@${parent.version}` : parentName}>${alias}`] = version;
  }
  return overrides;
}

/** Every package below the `node_modules` directories of `directory`, at any depth. */
function installedBelow(directory: string): InstalledPackage[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.name === "package.json" && /\/node_modules\/(@[^/]+\/)?[^/]+$/.test(entry.parentPath))
    .map((entry) => JSON.parse(readFileSync(join(entry.parentPath, entry.name), "utf8")) as InstalledPackage);
}

function run(directory: string, ...command: string[]): void {
  const { status, stdout, stderr } = spawnSync(command[0], command.slice(1), { cwd: directory, encoding: "utf8" });
  if (status !== 0) throw new Error(`web-lockfile: \`${command.join(" ")}\` failed:\n${stdout}${stderr}`);
}

function write(): string[] {
  const work = mkdtempSync(join(tmpdir(), "web-lockfile-"));
  try {
    const bunLock = readFileSync(join(ROOT, "bun.lock"), "utf8");
    const { workspaces } = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")) as { workspaces: string[] };
    const manifests = ["package.json", ...workspaces.map((directory) => join(directory, "package.json"))];
    for (const file of ["bun.lock", ...manifests]) {
      mkdirSync(dirname(join(work, file)), { recursive: true });
      writeFileSync(join(work, file), readFileSync(join(ROOT, file)));
    }

    run(work, "bun", "install", "--frozen-lockfile", "--ignore-scripts");
    const listed = JSON.parse(readFileSync(join(ROOT, "scripts/web-install-scripts.json"), "utf8")) as Record<string, string>;
    const unlisted = unlistedInstallScripts(installedBelow(work), listed);
    if (unlisted.length > 0) return unlisted.map((name) => `${name} has an install script: say in scripts/web-install-scripts.json how it is covered`);

    for (const directory of ["", ...workspaces]) rmSync(join(work, directory, "node_modules"), { recursive: true, force: true });
    const settings = readFileSync(join(ROOT, "pnpm-workspace.yaml"), "utf8");
    writeFileSync(join(work, "pnpm-workspace.yaml"), `${settings}\noverrides: ${JSON.stringify(overridesOf(bunLock))}\n`);
    run(work, "bun", "x", PNPM, "install", "--lockfile-only", "--ignore-scripts");

    // The overrides are `bun.lock` over again, and Bazel does not read them.
    const lock = readFileSync(join(work, "pnpm-lock.yaml"), "utf8").replace(/^overrides:\n(?: .*\n)+\n/m, "");
    const disagreements = lockDisagreements(bunLock, lock);
    if (disagreements.length === 0) writeFileSync(join(ROOT, "pnpm-lock.yaml"), withoutRegistryAddresses(lock));
    return disagreements;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

function check(): string[] {
  const lock = join(ROOT, "pnpm-lock.yaml");
  if (!existsSync(lock)) return ["there is no pnpm-lock.yaml"];
  return lockDisagreements(readFileSync(join(ROOT, "bun.lock"), "utf8"), readFileSync(lock, "utf8"));
}

if (import.meta.main) {
  const command = process.argv[2];
  if (command !== "write" && command !== "check") {
    console.error("usage: bun scripts/web-lockfile.ts write|check");
    process.exit(2);
  }
  const problems = command === "write" ? write() : check();
  for (const problem of problems) console.error(`web-lockfile: ${problem}`);
  if (problems.length > 0 && command === "check") console.error("web-lockfile: derive the lock again: bun scripts/web-lockfile.ts write");
  if (problems.length === 0) console.log("web-lockfile: pnpm-lock.yaml agrees with bun.lock");
  process.exit(problems.length > 0 ? 1 : 0);
}
