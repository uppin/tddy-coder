#!/usr/bin/env bun
/**
 * Regenerates `bazel/linux-desktop-packages.json`, the packages `bazel/linux_desktop_sysroot.bzl` assembles.
 *
 *   bun scripts/linux-desktop-packages.ts [--snapshot 20261220T000000Z]
 *
 * It reads the Ubuntu 22.04 (`jammy`, `jammy-updates`, `jammy-security`) package indices as they stood at the
 * snapshot, takes the newest version of each package, and follows `Depends` and `Pre-Depends` from `ROOTS`.
 * Every URL is a `snapshot.ubuntu.com` one, which serves that exact file for good: a mirror path disappears
 * at the next security update. Without `--snapshot` the snapshot the file already names is reused, so a
 * run without arguments reproduces the committed list.
 */

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const PINS = join(import.meta.dir, "..", "bazel", "linux-desktop-packages.json");
const ARCHITECTURES = ["amd64", "arm64"] as const;
const SUITES = ["jammy", "jammy-updates", "jammy-security"];
const COMPONENTS = ["main", "universe"];

/** What `tddy-desktop` compiles and links against, and the `pkgconf` that resolves it. */
const ROOTS = [
  "libwebkit2gtk-4.1-dev",
  "libsoup-3.0-dev",
  "libjavascriptcoregtk-4.1-dev",
  "libgtk-3-dev",
  "libdbus-1-dev",
  "libdrm-dev",
  "libgbm-dev",
  "libx11-dev",
  "libc6-dev",
  "libgcc-11-dev",
  "libstdc++-11-dev",
  "linux-libc-dev",
  "pkgconf",
];

/**
 * Packages `Depends` reaches that put nothing a link or a test loads into a sysroot: interpreters,
 * maintainer-script, packaging and desktop-session tools, themes and data, the sanitizer runtimes, GNU
 * binutils (the linker is the hermetic toolchain's), and the GPU drivers, which GL loads at run time only
 * to draw. The sanitizer runtimes, binutils and drivers also differ per architecture.
 */
const LEFT_OUT = new Set([
  "adduser",
  "adwaita-icon-theme",
  "base-files",
  "bash",
  "binutils",
  "binutils-aarch64-linux-gnu",
  "binutils-common",
  "binutils-x86-64-linux-gnu",
  "bubblewrap",
  "bzip2",
  "coreutils",
  "dbus",
  "dbus-user-session",
  "dconf-gsettings-backend",
  "dconf-service",
  "debconf",
  "debianutils",
  "dictionaries-common",
  "dpkg",
  "dpkg-dev",
  "emacsen-common",
  "fontconfig-config",
  "fonts-dejavu-core",
  "gir1.2-atk-1.0",
  "gsettings-desktop-schemas",
  "gtk-update-icon-cache",
  "hicolor-icon-theme",
  "humanity-icon-theme",
  "hunspell-en-us",
  "init-system-helpers",
  "iso-codes",
  "libasan6",
  "libatomic1",
  "libbinutils",
  "libcc1-0",
  "libctf-nobfd0",
  "libctf0",
  "libdpkg-perl",
  "libdrm-amdgpu1",
  "libdrm-etnaviv1",
  "libdrm-freedreno1",
  "libdrm-intel1",
  "libdrm-nouveau2",
  "libdrm-radeon1",
  "libdrm-tegra0",
  "libgl1-mesa-dri",
  "libglib2.0-bin",
  "libglib2.0-data",
  "libglib2.0-dev-bin",
  "libgomp1",
  "libgtk-3-bin",
  "libgtk-3-common",
  "libhwasan0",
  "libitm1",
  "libllvm15",
  "liblsan0",
  "libpam-systemd",
  "libquadmath0",
  "libtext-iconv-perl",
  "libtsan0",
  "libubsan1",
  "lsb-base",
  "lto-disabled-list",
  "make",
  "mawk",
  "openssl",
  "pango1.0-tools",
  "patch",
  "perl",
  "perl-base",
  "pkg-config",
  "python3",
  "python3-minimal",
  "sensible-utils",
  "systemd",
  "systemd-sysv",
  "tar",
  "ubuntu-mono",
  "ucf",
  "xdg-dbus-proxy",
  "xdg-desktop-portal",
  "xdg-desktop-portal-gtk",
  "xkb-data",
  "xorg-sgml-doctools",
  "xz-utils",
]);

type Arch = (typeof ARCHITECTURES)[number];
export type Entry = { name: string; version: string; url: string; sha256: string };
export type IndexedPackage = Entry & { depends: string[][]; provides: string[] };

/** A character's weight in a Debian version's non-digit part: `~` sorts first, then the end, then letters. */
function weight(char: string | undefined): number {
  if (char === undefined || /[0-9]/.test(char)) return 0;
  if (char === "~") return -1;
  return /[A-Za-z]/.test(char) ? char.charCodeAt(0) : char.charCodeAt(0) + 256;
}

function compareParts(left: string, right: string): number {
  let i = 0;
  let j = 0;
  while (i < left.length || j < right.length) {
    while ((i < left.length && !/[0-9]/.test(left[i])) || (j < right.length && !/[0-9]/.test(right[j]))) {
      const difference = weight(left[i]) - weight(right[j]);
      if (difference !== 0) return Math.sign(difference);
      i += 1;
      j += 1;
    }
    const digits = /^[0-9]*/;
    const a = digits.exec(left.slice(i))![0];
    const b = digits.exec(right.slice(j))![0];
    const difference = BigInt(a || "0") - BigInt(b || "0");
    if (difference !== 0n) return difference > 0n ? 1 : -1;
    i += a.length;
    j += b.length;
  }
  return 0;
}

/** `dpkg --compare-versions`: epoch, then upstream version, then revision. */
export function compareVersions(left: string, right: string): number {
  const split = (version: string) => {
    const colon = version.indexOf(":");
    const epoch = colon < 0 ? "0" : version.slice(0, colon);
    const rest = version.slice(colon + 1);
    const dash = rest.lastIndexOf("-");
    return [epoch, dash < 0 ? rest : rest.slice(0, dash), dash < 0 ? "0" : rest.slice(dash + 1)];
  };
  const [a, b] = [split(left), split(right)];
  return compareParts(a[0], b[0]) || compareParts(a[1], b[1]) || compareParts(a[2], b[2]);
}

/** The packages of one `Packages` index. `base` is the URL its `Filename`s are relative to. */
export function parseIndex(text: string, base: string): IndexedPackage[] {
  return text
    .split("\n\n")
    .filter((paragraph) => paragraph.trim() !== "")
    .map((paragraph) => {
      const fields = new Map<string, string>();
      for (const line of paragraph.split("\n")) {
        const match = /^([A-Za-z0-9-]+): (.*)$/.exec(line);
        if (match) fields.set(match[1], match[2]);
      }
      const relation = (field: string) =>
        (fields.get(field) ?? "")
          .split(",")
          .map((clause) => clause.split("|").map((alternative) => alternative.trim().split(/[\s:]/)[0]))
          .filter((clause) => clause[0] !== "");
      return {
        name: fields.get("Package")!,
        version: fields.get("Version")!,
        url: `${base}/${fields.get("Filename")}`,
        sha256: fields.get("SHA256")!,
        depends: [...relation("Pre-Depends"), ...relation("Depends")],
        provides: relation("Provides").map((clause) => clause[0]),
      };
    });
}

/** The newest version of each package across the indices. */
export function newest(indices: IndexedPackage[][]): Map<string, IndexedPackage> {
  const packages = new Map<string, IndexedPackage>();
  for (const candidate of indices.flat()) {
    const held = packages.get(candidate.name);
    if (!held || compareVersions(candidate.version, held.version) > 0) packages.set(candidate.name, candidate);
  }
  return packages;
}

/**
 * `roots` and everything they depend on. A clause is satisfied by its first alternative that is a package
 * or is provided by one; a clause naming a left-out package is skipped.
 */
export function closure(packages: Map<string, IndexedPackage>, roots: string[], leftOut: Set<string>): Entry[] {
  const providers = new Map<string, string[]>();
  for (const pkg of packages.values()) {
    for (const virtual of pkg.provides) providers.set(virtual, [...(providers.get(virtual) ?? []), pkg.name].sort());
  }
  const chosen = new Map<string, IndexedPackage>();
  const pending = [...roots];
  while (pending.length > 0) {
    const name = pending.pop()!;
    if (chosen.has(name)) continue;
    const pkg = packages.get(name);
    if (!pkg) throw new Error(`no package named ${name}`);
    chosen.set(name, pkg);
    for (const clause of pkg.depends) {
      if (clause.some((alternative) => leftOut.has(alternative) || chosen.has(alternative))) continue;
      const next = clause.map((alternative) => (packages.has(alternative) ? alternative : providers.get(alternative)?.[0]));
      const found = next.find((candidate) => candidate !== undefined);
      if (!found) throw new Error(`${name} depends on ${clause.join(" | ")}, which no index holds`);
      if (!leftOut.has(found)) pending.push(found);
    }
  }
  return [...chosen.values()]
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .map(({ name, version, url, sha256 }) => ({ name, version, url, sha256 }));
}

async function indicesOf(snapshot: string, arch: Arch): Promise<IndexedPackage[][]> {
  const base = `https://snapshot.ubuntu.com/ubuntu/${snapshot}`;
  const urls = SUITES.flatMap((suite) =>
    COMPONENTS.map((component) => `${base}/dists/${suite}/${component}/binary-${arch}/Packages.gz`),
  );
  return Promise.all(
    urls.map(async (url) => {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
      const text = new TextDecoder().decode(Bun.gunzipSync(new Uint8Array(await response.arrayBuffer())));
      return parseIndex(text, base);
    }),
  );
}

/** The snapshot the CLI was asked for: `--snapshot <moment>`, or `committed` with no argument. */
export function snapshotToResolve(args: string[], committed: string): string {
  const snapshot = args.length === 0 ? committed : args.length === 2 && args[0] === "--snapshot" ? args[1] : "";
  if (!/^\d{8}T\d{6}Z$/.test(snapshot)) {
    throw new Error("usage: bun scripts/linux-desktop-packages.ts [--snapshot YYYYMMDDTHHMMSSZ]");
  }
  return snapshot;
}

async function main(args: string[]): Promise<void> {
  const snapshot = snapshotToResolve(args, JSON.parse(readFileSync(PINS, "utf8")).snapshot);
  const packages = {} as Record<Arch, Entry[]>;
  for (const arch of ARCHITECTURES) {
    packages[arch] = closure(newest(await indicesOf(snapshot, arch)), ROOTS, LEFT_OUT);
    console.error(`${arch}: ${packages[arch].length} packages`);
  }
  const lines = (entries: Entry[]) => entries.map((entry) => `      ${JSON.stringify(entry)}`).join(",\n");
  writeFileSync(
    PINS,
    `{
  "distribution": "ubuntu-22.04",
  "snapshot": "${snapshot}",
  "packages": {
${ARCHITECTURES.map((arch) => `    "${arch}": [\n${lines(packages[arch])}\n    ]`).join(",\n")}
  }
}
`,
  );
}

if (import.meta.main) await main(process.argv.slice(2));
