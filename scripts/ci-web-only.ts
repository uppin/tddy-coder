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
 *   bun scripts/ci-web-only.ts --base <sha> --head <sha>
 *   bun scripts/ci-web-only.ts --all
 *
 * prints `mode=<value>`, the line the workflow appends to $GITHUB_OUTPUT.
 */

import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { readWorkspace, type Workspace } from "./web-affected";

export type CiMode = "web-only" | "docs-only" | "full";

/** Classify `changedFiles` (repo-relative paths) for the repository `workspace` describes. */
export function classifyChangedFiles(
  changedFiles: readonly string[],
  workspace: Workspace,
): CiMode {
  // TODO(n1): implement the fail-closed allowlist (green step 1 of the changeset).
  void changedFiles;
  void workspace;
  return "full";
}

/**
 * Run the CLI against the repository at `root`; returns the line to print.
 * `changedFilesBetween` lists the files changed between two commits (git, injected for tests).
 */
export function runCli(
  argv: readonly string[],
  root: string,
  changedFilesBetween: (base: string, head: string) => readonly string[],
): string {
  const workspace = readWorkspace(root);
  if (argv.includes("--all")) return `mode=${classifyChangedFiles([], workspace)}`;
  const base = argv[argv.indexOf("--base") + 1];
  const head = argv[argv.indexOf("--head") + 1];
  if (!base || !head) throw new Error("ci-web-only: --base and --head are required unless --all is given");
  return `mode=${classifyChangedFiles(changedFilesBetween(base, head), workspace)}`;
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

if (import.meta.main) {
  const root = resolve(import.meta.dir, "..");
  const line = runCli(process.argv.slice(2), root, (base, head) => gitChangedFiles(root, base, head));
  process.stdout.write(`${line}\n`);
}
