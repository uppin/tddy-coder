/**
 * Which CI a pull request needs, from its changed-file list — the decision behind skipping the
 * Rust jobs on a web-only PR (docs/dev/1-WIP/2026-12-12-ci-web-only-snapshot.md, #ci-web-only 1/1).
 *
 * Modes:
 *   web-only   every changed path is a JS workspace package or a web CI input; Rust jobs skip and
 *              the web shards stage their Rust binaries from the rolling snapshot release
 *   docs-only  every changed path is documentation; only Generated code and Web lint run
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

import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { readWorkspace, type Workspace } from "./web-affected";

export type CiMode = "web-only" | "docs-only" | "full";

/** How one changed path can move CI. `unknown` forces the full run — fail-closed. */
type PathKind = "web" | "docs" | "unknown";

/**
 * Repo-relative paths whose change only ever affects the web checks. `scripts/web-affected.ts`'s
 * GLOBAL_INPUTS minus the ones that can change a Rust outcome or the gate itself (`flake.*`,
 * `build-gate.yml`), which fall through to `full` instead.
 */
const WEB_CI_INPUTS: readonly string[] = [
  "package.json",
  "bun.lock",
  "bunfig.toml",
  ".github/workflows/web.yml",
  ".github/workflows/storybook.yml",
  "scripts/web-affected.ts",
  "scripts/web-ci.ts",
  "scripts/web-package-boundary.ts",
  // Every package's vite.config.ts pre-bundles through it.
  "scripts/vite-prebundle.ts",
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

/** Classify one repo-relative changed path for the repository `workspace` describes. */
function classifyPath(filePath: string, workspace: Workspace): PathKind {
  if (filePath === "docs" || filePath.startsWith("docs/") || filePath.endsWith(".md")) {
    return "docs";
  }
  if (WEB_CI_INPUTS.includes(filePath) || WEB_LINT_RULE_TESTS.includes(filePath)) {
    return "web";
  }
  // The JS workspace packages, read from the root `workspaces` list — never restated here.
  if (workspace.packages.some((pkg) => filePath.startsWith(`${pkg.dir}/`))) {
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

/** Classify `changedFiles` (repo-relative paths) for the repository `workspace` describes. */
export function classifyChangedFiles(
  changedFiles: readonly string[],
  workspace: Workspace,
): CiMode {
  // An empty diff is unclassifiable: full.
  if (changedFiles.length === 0) return "full";
  const kinds = changedFiles.map((filePath) => classifyPath(filePath, workspace));
  // Fail closed: any path this allowlist does not recognise runs everything.
  if (kinds.some((kind) => kind === "unknown")) return "full";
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
  const workspace = readWorkspace(root);
  // `--all` (a master push or a dispatch): everything changed, so the fast paths never apply.
  if (argv.includes("--all")) return "mode=full";
  const masterRef = argv[argv.indexOf("--master") + 1];
  const head = argv[argv.indexOf("--head") + 1];
  if (!masterRef || !head) throw new Error("ci-web-only: --master and --head are required unless --all is given");
  return `mode=${classifyChangedFiles(classificationFiles(changedFilesBetween, mergeBaseBetween, masterRef, head), workspace)}`;
}

/** Repo-relative files changed between `base` and `head`, renames split into delete + add. */
function gitChangedFiles(root: string, base: string, head: string): string[] {
  const out = execFileSync(
    "git",
    ["diff", "--name-only", "--no-renames", `${base}...${head}`],
    { cwd: root, encoding: "utf8" },
  );
  return out.split("\n").filter((line) => line.length > 0);
}

/** The merge-base commit of `ref` and `head` in the repository at `root`. */
function gitMergeBase(root: string, ref: string, head: string): string {
  return execFileSync("git", ["merge-base", ref, head], { cwd: root, encoding: "utf8" }).trim();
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
