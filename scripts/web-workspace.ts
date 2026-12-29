/**
 * Which JS workspace packages a change affects. It decides which `Web test shard` jobs a pull request
 * starts (`scripts/web-component-groups.ts`), whether the web tests with Rust programs run
 * (`scripts/release-scope.ts`), and which paths are web paths (`scripts/ci-web-only.ts`).
 *
 * A package is affected when a file under its directory changed, when a workspace package it depends
 * on (`workspace:*` in `dependencies` or `devDependencies`, transitively) is affected, or when a
 * global input changed — the lockfile, the root manifest, the
 * toolchain, or the CI machinery itself.
 */

import { readFileSync } from "node:fs";
import { join } from "node:path";

/** One workspace package, as the root `workspaces` list and its own `package.json` describe it. */
export interface WorkspacePackage {
  /** `name` from the package's `package.json`. */
  readonly name: string;
  /** Directory relative to the repository root, e.g. `packages/tddy-web`, no trailing slash. */
  readonly dir: string;
  /** Names of the workspace packages it depends on (`workspace:*` in dependencies or devDependencies). */
  readonly workspaceDeps: readonly string[];
}

export interface Workspace {
  readonly packages: readonly WorkspacePackage[];
}

/** Paths, relative to the repository root, whose change affects every package. */
export const GLOBAL_INPUTS: readonly string[] = [
  "package.json",
  "bun.lock",
  "bunfig.toml",
  "flake.nix",
  "flake.lock",
  ".github/workflows/build-gate.yml",
  "scripts/web-workspace.ts",
  // Every package's vite.config.ts pre-bundles through it.
  "scripts/vite-prebundle.ts",
  // Every package's boundary rule test runs it.
  "scripts/web-package-boundary.ts",
];

/** What the component tests are built from under Bazel, beside the global inputs. */
export const COMPONENT_TEST_INPUTS: readonly string[] = [
  "MODULE.bazel",
  ".bazelrc",
  ".bazelversion",
  "pnpm-lock.yaml",
  "bazel/web.bzl",
  "bazel/web-bundle-driver.mjs",
  "bazel/web-component-driver.mjs",
  "bazel/web-component-port.mjs",
  ".github/workflows/bazel-web.yml",
  // It deals the specs to groups and shards.
  "scripts/web-component-groups.ts",
];

/** The subset of a `package.json` read here. */
interface PackageManifest {
  readonly name?: unknown;
  readonly workspaces?: unknown;
  readonly dependencies?: Record<string, string>;
  readonly devDependencies?: Record<string, string>;
}

/** Read the workspace rooted at `root`: the root `workspaces` list and each member's `package.json`. */
export function readWorkspace(root: string): Workspace {
  const rootManifestPath = join(root, "package.json");
  const members = readManifest(rootManifestPath).workspaces;
  if (!Array.isArray(members) || !members.every((m): m is string => typeof m === "string")) {
    throw new Error(`${rootManifestPath}: "workspaces" must be a list of package directories`);
  }
  return { packages: members.map((member) => readMember(root, member)) };
}

/** Names of the packages in `workspace` that `changedFiles` (repo-relative paths) affect. */
export function affectedPackages(
  changedFiles: readonly string[],
  workspace: Workspace,
  globalInputs: readonly string[] = GLOBAL_INPUTS,
): Set<string> {
  if (changedFiles.some((file) => globalInputs.includes(file))) {
    return new Set(workspace.packages.map((pkg) => pkg.name));
  }

  const affected = new Set<string>();
  for (const pkg of workspace.packages) {
    const touched = changedFiles.some((file) => file.startsWith(`${pkg.dir}/`));
    if (touched) affected.add(pkg.name);
  }

  // A dependent of an affected package is affected too, however far the chain runs.
  let grew = true;
  while (grew) {
    grew = false;
    for (const pkg of workspace.packages) {
      if (!affected.has(pkg.name) && pkg.workspaceDeps.some((dep) => affected.has(dep))) {
        affected.add(pkg.name);
        grew = true;
      }
    }
  }
  return affected;
}

function readMember(root: string, member: string): WorkspacePackage {
  const dir = member.replace(/^\.\//, "").replace(/\/+$/, "");
  if (dir.includes("*")) {
    throw new Error(`web-workspace: workspace "${member}" is a glob; list each package directory`);
  }
  const manifestPath = join(root, dir, "package.json");
  const manifest = readManifest(manifestPath);
  if (typeof manifest.name !== "string") {
    throw new Error(`${manifestPath}: "name" must be a string`);
  }
  return { name: manifest.name, dir, workspaceDeps: workspaceDependencies(manifest) };
}

function workspaceDependencies(manifest: PackageManifest): string[] {
  const specs = [
    ...Object.entries(manifest.dependencies ?? {}),
    ...Object.entries(manifest.devDependencies ?? {}),
  ];
  const names = specs
    .filter(([, spec]) => spec.startsWith("workspace:"))
    .map(([name]) => name);
  return [...new Set(names)];
}

function readManifest(path: string): PackageManifest {
  return JSON.parse(readFileSync(path, "utf8")) as PackageManifest;
}
