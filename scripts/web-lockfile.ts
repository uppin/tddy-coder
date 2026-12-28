/**
 * The npm lock Bazel reads is derived from `bun.lock`, which stays the source of the versions
 * because `bun install` stays what developers and the Vite dev servers run.
 *
 *   bun scripts/web-lockfile.ts write
 *   bun scripts/web-lockfile.ts check
 *
 * `write` copies `bun.lock`, the root `package.json` and `pnpm-workspace.yaml`, and every workspace
 * package's `package.json`, into a temporary directory. There `bun install --yarn --ignore-scripts`
 * writes a yarn lock, `bun x pnpm@<PNPM_VERSION> import` turns it into `pnpm-lock.yaml`, and
 * `withoutRegistryAddresses` strips the registry addresses the import records. It refuses, before
 * writing anything, when an installed npm package has a preinstall, install or postinstall script
 * and is not listed in `scripts/web-install-scripts.json`: a package cannot enter the lock without
 * `write`, so this is where a new one is caught. `pnpm-lock.yaml` is written at the root.
 *
 * The import and `bun.lock` disagree in three ways, and `write` reconciles them from `bun.lock`
 * before it writes, so the lock names the versions `bun.lock` names:
 *
 * - pnpm re-resolves a floating spec (`latest`) and an aliased one (`npm:…`) to the registry's
 *   current version. The version it replaced is the newest one `bun.lock` records below it, so the
 *   entry is rewritten to that version, with its integrity, and every reference to it follows.
 * - pnpm resolves a peer or a range once, where `bun.lock` holds two versions of the package. The
 *   version only `bun.lock` has is added as an entry of its own, with the dependencies `bun.lock`
 *   records for it, resolved the way `bun` resolved them for its parent.
 * - `bun.lock` names the packages another package bundles (it materialises them); the pnpm lock
 *   leaves them inside the parent's tarball. Those entries are the parent's business and are not
 *   compared.
 *
 * `write` refuses to write a lock that still disagrees. `check` compares the two committed locks
 * with `lockDisagreements`; it installs and downloads nothing, and on a disagreement it exits 1 and
 * says `bun scripts/web-lockfile.ts write`.
 */
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

/** The pnpm that turns bun's yarn lock into Bazel's lock. */
const PNPM_VERSION = "10.34.10";

/** The scripts an npm package runs when it is installed, and that must be listed to be allowed. */
const INSTALL_SCRIPTS = ["preinstall", "install", "postinstall"];

/** The npm packages that may run an install script, and how each is covered. */
const LISTED_INSTALL_SCRIPTS = join(import.meta.dir, "web-install-scripts.json");

/** The root of the repository, this script's directory's parent. */
const ROOT = join(import.meta.dir, "..");

/**
 * A tolerant reader of `bun.lock`, which holds comments and trailing commas inside its JSON. Drops
 * what JSON does not take, outside strings.
 */
function tolerantJson(text: string): unknown {
  let out = "";
  let inString = false;
  for (let index = 0; index < text.length; index++) {
    const character = text[index];
    if (inString) {
      out += character;
      if (character === "\\") {
        out += text[index + 1];
        index++;
      } else if (character === '"') inString = false;
      continue;
    }
    if (character === '"') {
      inString = true;
      out += character;
    } else if (character === "/" && text[index + 1] === "/") {
      while (index < text.length && text[index] !== "\n") index++;
      out += "\n";
    } else if (character === ",") {
      let next = index + 1;
      while (next < text.length && " \t\r\n".includes(text[next])) next++;
      if (text[next] !== "}" && text[next] !== "]") out += character;
    } else {
      out += character;
    }
  }
  return JSON.parse(out);
}

/** One package of `bun.lock`, as its entry holds it. */
type BunEntry = {
  /** the bun.lock key: the package's name, or the path of the tree position it sits at */
  key: string;
  name: string;
  version: string;
  integrity?: string;
  dependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
  optionalPeers?: string[];
  /** whether the package rides inside its parent's tarball */
  bundled: boolean;
};

/** Every entry of `bun.lock`, by its key. */
function bunEntries(bunLock: string): Map<string, BunEntry> {
  const entries = new Map<string, BunEntry>();
  const { packages } = tolerantJson(bunLock) as { packages: Record<string, [string, ...unknown[]]> };
  for (const [key, value] of Object.entries(packages)) {
    const at = value[0].lastIndexOf("@");
    if (at <= 0) continue;
    const version = value[0].slice(at + 1);
    if (version.startsWith("workspace:")) continue; // a workspace package is not an npm package
    const settings = (typeof value[2] === "object" && value[2] !== null ? value[2] : {}) as Record<string, unknown>;
    entries.set(key, {
      key,
      name: value[0].slice(0, at),
      version,
      integrity: typeof value[3] === "string" ? value[3] : undefined,
      dependencies: asVersions(settings["dependencies"]),
      optionalDependencies: asVersions(settings["optionalDependencies"]),
      peerDependencies: asVersions(settings["peerDependencies"]),
      optionalPeers: Array.isArray(settings["optionalPeers"]) ? (settings["optionalPeers"] as string[]) : undefined,
      bundled: settings["bundled"] === true,
    });
  }
  return entries;
}

const asVersions = (value: unknown) => (typeof value === "object" && value !== null ? (value as Record<string, string>) : undefined);

/** The versions of every npm package `bun.lock` names: a package may have several. */
function versionsOfBunLock(bunLock: string): Map<string, Set<string>> {
  const versions = new Map<string, Set<string>>();
  for (const entry of bunEntries(bunLock).values()) {
    if (entry.bundled) continue; // rides inside its parent's tarball; the pnpm lock keeps it there
    const held = versions.get(entry.name) ?? new Set<string>();
    held.add(entry.version);
    versions.set(entry.name, held);
  }
  return versions;
}

/**
 * The versions of every npm package a pnpm lock's `packages` section names. Keys are
 * `name@version` (quoted when the name starts with `@`), with the peer resolution a key may carry
 * in parentheses read past.
 */
function versionsOfPnpmLock(pnpmLock: string): Map<string, Set<string>> {
  const versions = new Map<string, Set<string>>();
  let inPackages = false;
  for (const line of pnpmLock.split("\n")) {
    if (line === "packages:") {
      inPackages = true;
      continue;
    }
    if (inPackages && /^[^ \t]/.test(line)) inPackages = false; // the next top-level section
    if (!inPackages) continue;
    const key = line.match(/^  (?:'([^']+)'|(\S+)):\s*$/);
    if (!key) continue;
    const entry = (key[1] ?? key[2]).replace(/\(.*\)$/, "");
    const at = entry.lastIndexOf("@");
    if (at <= 0) continue;
    const held = versions.get(entry.slice(0, at)) ?? new Set<string>();
    held.add(entry.slice(at + 1));
    versions.set(entry.slice(0, at), held);
  }
  return versions;
}

const sorted = (versions: Iterable<string>) => [...versions].sort();
const joined = (versions: Iterable<string>) => sorted(versions).join(", ");

/**
 * What the pnpm lock says that `bun.lock` does not, and the other way round. A name whose
 * single versions differ says both; a version on one side only says which side holds it.
 */
export function lockDisagreements(bunLock: string, pnpmLock: string): string[] {
  const bun = versionsOfBunLock(bunLock);
  const pnpm = versionsOfPnpmLock(pnpmLock);
  const disagreements: string[] = [];
  for (const name of [...new Set([...bun.keys(), ...pnpm.keys()])].sort()) {
    const inBun = bun.get(name) ?? new Set<string>();
    const inPnpm = pnpm.get(name) ?? new Set<string>();
    if (joined(inBun) === joined(inPnpm)) continue;
    if (inBun.size === 1 && inPnpm.size === 1) {
      disagreements.push(`${name}: bun.lock has ${joined(inBun)}, pnpm-lock.yaml has ${joined(inPnpm)}`);
      continue;
    }
    for (const version of sorted(inBun)) {
      if (!inPnpm.has(version)) disagreements.push(`${name}: ${version} is only in bun.lock`);
    }
    for (const version of sorted(inPnpm)) {
      if (!inBun.has(version)) disagreements.push(`${name}: ${version} is only in pnpm-lock.yaml`);
    }
  }
  return disagreements;
}

/**
 * The pnpm lock without the registry addresses the import records: the lock names versions and
 * checksums, and the registry is the one of the host or of CI, never a part of the file.
 */
export function withoutRegistryAddresses(pnpmLock: string): string {
  return pnpmLock.replace(/,?\s*tarball:\s*https?:\/\/[^}]*/g, "");
}

/** Whether a package's scripts hold one that runs at install time. */
const hasInstallScript = (scripts: Record<string, unknown>) => INSTALL_SCRIPTS.some((name) => name in scripts);

/**
 * The installed packages that run an install script and are not listed with how they are covered.
 * A package whose only scripts are its own development (`build`, `test`, …) is not one of them.
 */
export function unlistedInstallScripts(installed: { name: string; scripts?: Record<string, unknown> }[], listed: Record<string, string>): string[] {
  return installed
    .filter((pkg) => hasInstallScript(pkg.scripts ?? {}) && !(pkg.name in listed))
    .map((pkg) => pkg.name)
    .sort();
}

// --- reconciliation: the derived lock says what bun.lock says ---

/** Compares two versions the way semver orders them. */
function olderThan(left: string, right: string): number {
  const release = (version: string) => version.split("-")[0].split(".").map(Number);
  const [a, b] = [release(left), release(right)];
  for (let index = 0; index < 3; index++) {
    if ((a[index] ?? 0) !== (b[index] ?? 0)) return (a[index] ?? 0) - (b[index] ?? 0);
  }
  return left.localeCompare(right);
}

/** The entry of `bun.lock` a package's name and version sit at: its own key, else the path it is nested under. */
function keyOf(entries: Map<string, BunEntry>, name: string, version: string): string | undefined {
  if (entries.get(name)?.version === version) return name;
  for (const [key, entry] of entries) {
    if (entry.name === name && entry.version === version) return key;
  }
  return undefined;
}

/** The version `bun` resolved `dependency` to under `parentKey`: nested beside the parent first, then hoisted. */
function resolvedUnder(entries: Map<string, BunEntry>, parentKey: string, dependency: string): string | undefined {
  return (
    entries.get(`${parentKey}/${dependency}`)?.version ??
    entries.get(dependency)?.version ??
    [...entries.values()].filter((entry) => entry.name === dependency).map((entry) => entry.version)[0]
  );
}

/** The quote a YAML key needs: scoped names are quoted, and so is anything with a character outside a name, a version or a path. */
const quoted = (key: string) => (key.startsWith("@") || !/^[\w@/.-]+$/.test(key) ? `'${key}'` : key);

/** The quote a YAML scalar value needs: anything a plain version or range is not reads as another YAML construct. */
const scalar = (value: string) => (/^[\w~^][\w~^./+-]*$/.test(value) ? value : `'${value}'`);

/** The version a pnpm packages entry names, from its key line. */
const pnpmKeyOf = (line: string) => {
  const key = line.match(/^  (?:'([^']+)'|(\S+)):\s*$/);
  return key ? (key[1] ?? key[2]).replace(/\(.*\)$/, "") : undefined;
};

/** The text of one packages entry, from `bun.lock`'s record of the package. */
function packagesEntryOf(entry: BunEntry, entries: Map<string, BunEntry>): string {
  if (!entry.integrity) throw new Error(`web-lockfile: bun.lock records no integrity for ${entry.name}@${entry.version}`);
  const lines = [`  ${quoted(`${entry.name}@${entry.version}`)}:`, `    resolution: {integrity: ${entry.integrity}}`];
  if (entry.peerDependencies && Object.keys(entry.peerDependencies).length > 0) {
    lines.push("    peerDependencies:");
    for (const [name, spec] of Object.entries(entry.peerDependencies)) lines.push(`      ${quoted(name)}: ${scalar(spec)}`);
    for (const name of entry.optionalPeers ?? []) {
      lines.push("    peerDependenciesMeta:");
      lines.push(`      ${quoted(name)}:`);
      lines.push("        optional: true");
    }
  }
  if (entry.optionalDependencies && Object.keys(entry.optionalDependencies).length > 0) {
    lines.push("    optionalDependencies:");
    for (const [name] of Object.entries(entry.optionalDependencies)) {
      const version = resolvedUnder(entries, entry.key, name);
      if (!version) throw new Error(`web-lockfile: bun.lock resolves no ${name} for ${entry.name}@${entry.version}`);
      lines.push(`      ${quoted(name)}: ${version}`);
    }
  }
  return lines.join("\n");
}

/** The text of one snapshot entry, with the dependencies resolved the way `bun` resolved them for the parent. */
function snapshotEntryOf(entry: BunEntry, entries: Map<string, BunEntry>): string {
  const dependencies = Object.entries(entry.dependencies ?? {}).map(([name]) => {
    const version = resolvedUnder(entries, entry.key, name);
    if (!version) throw new Error(`web-lockfile: bun.lock resolves no ${name} for ${entry.name}@${entry.version}`);
    return `      ${quoted(name)}: ${version}`;
  });
  const body = dependencies.length > 0 ? `    dependencies:\n${dependencies.join("\n")}` : "    {}";
  return `  ${quoted(`${entry.name}@${entry.version}`)}:\n${body}`;
}

/** Inserts `entry`, followed by the blank line entries are separated by, into `section`'s block of the lock. */
function insertIntoSection(lock: string, section: string, entry: string, key: string): string {
  const lines = lock.split("\n");
  const start = lines.findIndex((line) => line === `${section}:`);
  if (start < 0) throw new Error(`web-lockfile: the pnpm lock holds no ${section} section`);
  let insertAt = -1;
  for (let index = start + 1; index < lines.length; index++) {
    const line = lines[index];
    if (/^[^ \t]/.test(line)) break; // the next top-level section
    const entryKey = pnpmKeyOf(line);
    if (entryKey && entryKey > key) {
      insertAt = index;
      break;
    }
  }
  if (insertAt < 0) {
    insertAt = lines.findIndex((line, index) => index > start && /^[^ \t]/.test(line));
    if (insertAt < 0) insertAt = lines.length;
  }
  lines.splice(insertAt, 0, ...entry.split("\n"), "");
  return lines.join("\n");
}

/**
 * Rewrites the imported lock so that it says what `bun.lock` says: the version pnpm re-resolved is
 * replaced by the one of `bun.lock` it replaced, and the versions only `bun.lock` has are added.
 * Refuses with what is left when a difference can be reconciled no other way.
 */
function reconcileWithBun(pnpmLock: string, bunLock: string): string {
  const entries = bunEntries(bunLock);
  let lock = pnpmLock;

  // The versions pnpm re-resolved: paired with the newest version of `bun.lock` below them, which
  // is the one the re-resolution replaced.
  const replacements: { name: string; from: string; to: string }[] = [];
  const bun = versionsOfBunLock(bunLock);
  const pnpm = versionsOfPnpmLock(pnpmLock);
  for (const [name, inPnpm] of pnpm) {
    const inBun = bun.get(name) ?? new Set<string>();
    const extra = sorted(inPnpm).filter((version) => !inBun.has(version));
    if (extra.length === 0) continue;
    const missing = sorted(inBun).filter((version) => !inPnpm.has(version));
    const predecessor = [...missing].filter((version) => olderThan(version, extra[0]) < 0).sort(olderThan).at(-1);
    if (extra.length !== 1 || predecessor === undefined) {
      throw new Error(`web-lockfile: ${name} has ${joined(inPnpm)} in pnpm-lock.yaml and ${joined(inBun)} in bun.lock; no single version of bun.lock replaces ${joined(extra)}`);
    }
    replacements.push({ name, from: extra[0], to: predecessor });
  }
  for (const { name, from, to } of replacements) {
    const bunKey = keyOf(entries, name, to);
    const bunEntry = bunKey ? entries.get(bunKey) : undefined;
    if (!bunEntry?.integrity) throw new Error(`web-lockfile: bun.lock records no integrity for ${name}@${to}`);
    const entryStart = lock.indexOf(`  ${quoted(`${name}@${from}`)}:`);
    if (entryStart < 0) throw new Error(`web-lockfile: pnpm-lock.yaml holds no entry of ${name}@${from}`);
    const integrityEnd = lock.indexOf("\n", lock.indexOf("integrity:", entryStart));
    if (integrityEnd < 0) throw new Error(`web-lockfile: the entry of ${name}@${from} holds no integrity`);
    lock = lock.slice(0, entryStart) + lock.slice(entryStart).replace(`${name}@${from}`, `${name}@${to}`).replace(/integrity: [^,}]+/, `integrity: ${bunEntry.integrity}`);
    // Every reference follows: the entry's key and snapshot key (`name@from`), the dep lines that
    // name it (`name: from`), and the version of an importer that names the package directly.
    lock = lock.split(`${name}@${from}`).join(`${name}@${to}`);
    lock = lock
      .split("\n")
      .map((line) => line.replace(new RegExp(`^(\\s*'${name}'|\\s*${name}): ${from}(\\(.*\\))?\\s*$`), (line) => line.replace(` ${from}`, ` ${to}`)))
      .join("\n");
    lock = lock.replace(
      new RegExp(`(['"]${name.replace(/[/@]/g, "\\$&")}['"]:\\n\\s*specifier: [^\\n]*\\n\\s*version: )${from}`, "g"),
      `$1${to}`,
    );
  }

  // The versions only `bun.lock` has: entries of their own, with the dependencies resolved the way
  // `bun` resolved them for their parent.
  for (const [name, inBun] of bun) {
    const inPnpm = pnpm.get(name) ?? new Set<string>();
    for (const version of sorted(inBun)) {
      if (inPnpm.has(version) || replacements.some((r) => r.name === name && r.to === version)) continue;
      const bunKey = keyOf(entries, name, version);
      const entry = bunKey ? entries.get(bunKey) : undefined;
      if (!entry) throw new Error(`web-lockfile: bun.lock holds no entry of ${name}@${version}`);
      lock = insertIntoSection(lock, "packages", packagesEntryOf(entry, entries), `${name}@${version}`);
      lock = insertIntoSection(lock, "snapshots", snapshotEntryOf(entry, entries), `${name}@${version}`);
    }
  }
  return lock;
}

/** The directories of one `node_modules` level: plain names, and the members of every scope. */
function packagesIn(nodeModules: string): { name: string; scripts?: Record<string, unknown> }[] {
  const installed: { name: string; scripts?: Record<string, unknown> }[] = [];
  for (const entry of readdirSync(nodeModules, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    if (entry.name.startsWith("@")) {
      for (const scoped of readdirSync(join(nodeModules, entry.name), { withFileTypes: true })) {
        if (scoped.isDirectory()) installed.push(packageAt(join(nodeModules, entry.name, scoped.name), `${entry.name}/${scoped.name}`));
      }
    } else {
      installed.push(packageAt(join(nodeModules, entry.name), entry.name));
    }
  }
  return installed;
}

function packageAt(directory: string, name: string): { name: string; scripts?: Record<string, unknown> } {
  const manifest = join(directory, "package.json");
  if (!existsSync(manifest)) return { name };
  return { name, scripts: (JSON.parse(readFileSync(manifest, "utf8")) as { scripts?: Record<string, unknown> }).scripts };
}

/** Every `node_modules` directory under `root`, at any depth. */
function nodeModulesUnder(root: string, found: string[] = []): string[] {
  for (const entry of readdirSync(root, { withFileTypes: true })) {
    const path = join(root, entry.name);
    if (!entry.isDirectory()) continue;
    if (entry.name === "node_modules") found.push(path);
    else if (entry.name !== ".bin" && !entry.name.startsWith(".")) nodeModulesUnder(path, found);
  }
  return found;
}

/** `bun install --yarn --ignore-scripts`, for the yarn lock `pnpm import` reads. */
function bunInstallYarn(directory: string): void {
  const run = spawnSync("bun", ["install", "--yarn", "--ignore-scripts"], { cwd: directory, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  if (run.status !== 0) throw new Error(`bun install --yarn failed in ${directory}:\n${run.stdout}${run.stderr}`);
}

/** `bun x pnpm@<PNPM_VERSION> import`, for the pnpm lock from the yarn lock. */
function pnpmImport(directory: string): void {
  const run = spawnSync("bun", ["x", `pnpm@${PNPM_VERSION}`, "import"], { cwd: directory, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  if (run.status !== 0) throw new Error(`pnpm import failed in ${directory}:\n${run.stdout}${run.stderr}`);
}

/** The package.json files `pnpm import` reads: the root's, and every workspace package's. */
function workspaceManifests(): string[] {
  const manifest = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")) as { workspaces?: string[] };
  return (manifest.workspaces ?? []).map((directory) => join(ROOT, directory, "package.json"));
}

/** Copies `file` into `directory` at the path it has below the repository root. */
function copyInto(file: string, directory: string): void {
  const target = join(directory, file.slice(ROOT.length + 1));
  mkdirSync(join(target, ".."), { recursive: true });
  writeFileSync(target, readFileSync(file));
}

async function write(): Promise<number> {
  const work = mkdtempSync("/tmp/web-lockfile-");
  try {
    for (const file of [join(ROOT, "bun.lock"), join(ROOT, "package.json"), join(ROOT, "pnpm-workspace.yaml"), ...workspaceManifests()]) {
      copyInto(file, work);
    }
    bunInstallYarn(work);

    // The install ran with its scripts off, so nothing executed; what a package would run at
    // install time is still readable in its manifest. One not listed cannot enter the lock.
    const installed = nodeModulesUnder(work).flatMap(packagesIn);
    const listed = JSON.parse(readFileSync(LISTED_INSTALL_SCRIPTS, "utf8")) as Record<string, string>;
    const unlisted = unlistedInstallScripts(installed, listed);
    if (unlisted.length > 0) {
      console.error(
        `web-lockfile: ${unlisted.map((name) => `"${name}"`).join(", ")} run an install script and are not in` +
          ` scripts/web-install-scripts.json. Say there how each is covered, or add a way that needs no script.`,
      );
      return 1;
    }

    pnpmImport(work);
    const bunLock = readFileSync(join(ROOT, "bun.lock"), "utf8");
    const reconciled = reconcileWithBun(readFileSync(join(work, "pnpm-lock.yaml"), "utf8"), bunLock);

    // The lock must say what bun.lock says, and be a lock a YAML reader can read, or it is not
    // written: a disagreement left here would fail `check` on every run after it.
    const left = lockDisagreements(bunLock, reconciled);
    if (left.length > 0) {
      console.error(`web-lockfile: the reconciled lock still disagrees with bun.lock:\n${left.map((line) => `  ${line}`).join("\n")}`);
      return 1;
    }
    if (Bun.YAML.parse(reconciled) === null) {
      console.error(`web-lockfile: the reconciled lock is not a YAML file a reader can read`);
      return 1;
    }
    writeFileSync(join(ROOT, "pnpm-lock.yaml"), withoutRegistryAddresses(reconciled));
    console.error(`web-lockfile: wrote pnpm-lock.yaml from bun.lock`);
    return 0;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

/** Compares the two committed locks; installs and downloads nothing. */
function check(): number {
  const disagreements = lockDisagreements(readFileSync(join(ROOT, "bun.lock"), "utf8"), readFileSync(join(ROOT, "pnpm-lock.yaml"), "utf8"));
  if (disagreements.length > 0) {
    console.error(`web-lockfile: pnpm-lock.yaml does not say what bun.lock says:\n${disagreements.map((line) => `  ${line}`).join("\n")}`);
    console.error(`Write the lock again: bun scripts/web-lockfile.ts write`);
    return 1;
  }
  console.error(`web-lockfile: pnpm-lock.yaml says what bun.lock says`);
  return 0;
}

if (import.meta.main) {
  const asked = process.argv[2];
  const usage = `usage: bun scripts/web-lockfile.ts write|check`;
  if (asked === "write") process.exit(await write());
  else if (asked === "check") process.exit(check());
  else {
    console.error(usage);
    process.exit(2);
  }
}
