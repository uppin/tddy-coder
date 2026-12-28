/**
 * Which CI a pull request needs, from its changed-file list — the decision behind skipping the
 * Rust jobs on a web-only PR (docs/dev/1-WIP/2026-12-12-ci-web-only-snapshot.md, #ci-web-only 1/1).
 *
 * The three Rust checks do not read it: they ask Bazel what changed (scripts/bazel-affected.ts).
 *
 * Modes:
 *   web-only   every changed path is a JS workspace package or a web CI input, and none is a file a
 *              Rust test reads (`RUST_TEST_INPUTS`) or a `BUILD.bazel`; Rust jobs skip and the web
 *              shards stage their Rust binaries from the rolling snapshot release
 *   docs-only  every changed path is documentation outside the Rust crates; only Generated code and Web lint run
 *   full       anything else — including an unknown path and an empty diff (fail-closed)
 *
 * CLI (the build gate; mirrors scripts/web-affected.ts):
 *
 *   bun scripts/ci-web-only.ts --master <ref> --head <sha>
 *   bun scripts/ci-web-only.ts --all
 *
 * The classification is cumulative: the diff runs from the merge-base of `masterRef` and `head`
 * to `head`, so a web-only PR stacked on a Rust-changing parent classifies `full` — the master
 * snapshot its web shards would use lacks the parent's changes (#snapshot-only 2/3).
 *
 * prints `mode=<value>`, the line the workflow appends to $GITHUB_OUTPUT.
 */

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { git } from "./real-git";
import { readWorkspace, type Workspace } from "./web-affected";

export type CiMode = "web-only" | "docs-only" | "full";

/** The repository as the classifier sees it: its JS workspace packages and its Cargo workspace members. */
export interface Repository extends Workspace {
  readonly cargoMembers: readonly string[];
}

/** How one changed path can move CI. `rust` and `unknown` force the full run — the latter fail-closed. */
type PathKind = "web" | "docs" | "rust" | "unknown";

/**
 * Repo-relative paths whose change only ever affects the web checks. `scripts/web-affected.ts`'s
 * GLOBAL_INPUTS minus the ones that can change a Rust outcome or the gate itself (`flake.*`,
 * `build-gate.yml`), which fall through to `full` instead.
 */
const WEB_CI_INPUTS: readonly string[] = [
  "package.json",
  "bun.lock",
  "bunfig.toml",
  // Bazel's npm packages, and the check that tests the web packages with them.
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "scripts/web-install-scripts.json",
  "scripts/web-lockfile.ts",
  ".github/workflows/bazel-web.yml",
  ".github/workflows/web.yml",
  ".github/workflows/storybook.yml",
  "scripts/web-affected.ts",
  "scripts/web-ci.ts",
  "scripts/web-package-boundary.ts",
  // Every package's vite.config.ts pre-bundles through it.
  "scripts/vite-prebundle.ts",
];

/**
 * Files of web packages that a Rust test reads. Each is a Rust input: a change to one runs the Rust jobs. Every
 * file a web package's `BUILD.bazel` exports belongs here, and `ci-web-only.test.ts` fails when one is missing.
 */
export const RUST_TEST_INPUTS: readonly string[] = [
  "packages/tddy-session-create-web/cypress/support/fixtures/start-session-tool-fields.json",
  "packages/tddy-web/cypress/support/fixtures/worktree-sort-order.json",
  "packages/tddy-workqueue-web/package.json",
];

/**
 * The script tests the `Web lint` job runs (`web.yml`'s "Web rule tests" step), file by file. A
 * test the gate itself depends on — `ci-web-only*.test.ts` — is deliberately absent: changing it
 * must force the full run it guards.
 */
const WEB_LINT_RULE_TESTS: readonly string[] = [
  "scripts/web-ci.test.ts",
  "scripts/web-workflows.test.ts",
  "scripts/web-package-boundary.test.ts",
  "scripts/livekit-import-boundary.test.ts",
  "scripts/livekit-rpc-package-name.test.ts",
  "scripts/no-ghostty.test.ts",
];

/** Read the JS packages from the root `package.json` and the Rust crates from the root `Cargo.toml`. */
export function readRepository(root: string): Repository {
  const path = join(root, "Cargo.toml");
  const manifest = Bun.TOML.parse(readFileSync(path, "utf8")) as { workspace?: { members?: unknown } };
  const members = manifest.workspace?.members;
  if (!Array.isArray(members) || !members.every((m): m is string => typeof m === "string" && !m.includes("*"))) {
    throw new Error(`${path}: "workspace.members" must be a list of crate directories, without globs`);
  }
  return { ...readWorkspace(root), cargoMembers: members };
}

/** Classify one repo-relative changed path for `repository`. */
function classifyPath(filePath: string, repository: Repository): PathKind {
  // Before the package rule below: these sit in web packages. A `BUILD.bazel` says what Rust tests see there.
  if (RUST_TEST_INPUTS.includes(filePath) || filePath.endsWith("/BUILD.bazel")) {
    return "rust";
  }
  // A crate is Rust wherever it lies, a JS package included (`tddy-desktop/src-tauri`), and whatever the file is
  // called: Bazel gives its targets every file of it, and some compile a `.md` in.
  if (repository.cargoMembers.some((member) => filePath.startsWith(`${member}/`))) {
    return "rust";
  }
  if (filePath === "docs" || filePath.startsWith("docs/") || filePath.endsWith(".md")) {
    return "docs";
  }
  if (WEB_CI_INPUTS.includes(filePath) || WEB_LINT_RULE_TESTS.includes(filePath)) {
    return "web";
  }
  // The JS workspace packages, read from the root `workspaces` list — never restated here.
  if (repository.packages.some((pkg) => filePath.startsWith(`${pkg.dir}/`))) {
    return "web";
  }
  return "unknown";
}

/**
 * The files a PR is classified on: everything changed between the merge-base of
 * `masterRef` and `head`, and `head` itself — the cumulative stack diff, so a Rust
 * change on any PR below this one in a stack forces `full` (#snapshot-only 2/3).
 */
export function classificationFiles(
  changedFilesBetween: (base: string, head: string) => readonly string[],
  mergeBaseBetween: (masterRef: string, head: string) => string,
  masterRef: string,
  head: string,
): string[] {
  const mergeBase = mergeBaseBetween(masterRef, head);
  return [...changedFilesBetween(mergeBase, head)];
}

/** Classify `changedFiles` (repo-relative paths) for `repository`. */
export function classifyChangedFiles(
  changedFiles: readonly string[],
  repository: Repository,
): CiMode {
  // An empty diff is unclassifiable: full.
  if (changedFiles.length === 0) return "full";
  const kinds = changedFiles.map((filePath) => classifyPath(filePath, repository));
  // Fail closed: any path this allowlist does not recognise runs everything.
  if (kinds.some((kind) => kind === "rust" || kind === "unknown")) return "full";
  if (kinds.every((kind) => kind === "docs")) return "docs-only";
  if (kinds.some((kind) => kind === "web")) return "web-only";
  return "full";
}

/**
 * Run the CLI against the repository at `root`; returns the line to print.
 * `changedFilesBetween` lists the files changed between two commits and `mergeBaseBetween`
 * resolves the merge-base of a ref and a commit (both git, injected for tests).
 */
export function runCli(
  argv: readonly string[],
  root: string,
  changedFilesBetween: (base: string, head: string) => readonly string[],
  mergeBaseBetween: (masterRef: string, head: string) => string,
): string {
  const repository = readRepository(root);
  // `--all` (a master push or a dispatch): everything changed, so the fast paths never apply.
  if (argv.includes("--all")) return "mode=full";
  const masterRef = argv[argv.indexOf("--master") + 1];
  const head = argv[argv.indexOf("--head") + 1];
  if (!masterRef || !head) throw new Error("ci-web-only: --master and --head are required unless --all is given");
  return `mode=${classifyChangedFiles(classificationFiles(changedFilesBetween, mergeBaseBetween, masterRef, head), repository)}`;
}

/** Repo-relative files changed between `base` and `head`, renames split into delete + add. */
function gitChangedFiles(root: string, base: string, head: string): string[] {
  const out = git(["diff", "--name-only", "--no-renames", `${base}...${head}`], root);
  return out.split("\n").filter((line) => line.length > 0);
}

/** The merge-base commit of `ref` and `head` in the repository at `root`. */
function gitMergeBase(root: string, ref: string, head: string): string {
  return git(["merge-base", ref, head], root).trim();
}

if (import.meta.main) {
  const root = resolve(import.meta.dir, "..");
  const line = runCli(
    process.argv.slice(2),
    root,
    (base, head) => gitChangedFiles(root, base, head),
    (ref, head) => gitMergeBase(root, ref, head),
  );
  process.stdout.write(`${line}\n`);
}
