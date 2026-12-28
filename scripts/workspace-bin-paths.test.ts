import { describe, expect, test } from "bun:test";
import { git } from "./real-git";

/**
 * A test finds the workspace binary it executes in the target directory of its OWN profile, never
 * through a literal `target/debug` path — otherwise the suite is debug-only, and run against release
 * binaries (master CI) it either fails "not built" or quietly executes a stale debug build.
 *
 * Rust tests go through `tddy_workspace_bins::{workspace_bin, workspace_example, built_workspace_bin}`;
 * TS/JS fixtures read `TDDY_WORKSPACE_BIN_DIR`, defaulting to `target/debug`.
 *
 * What is forbidden is a path JOIN that lands in `target/debug` — the shape every exec site had:
 *   `.join("../../target/debug/tddy-tools")`, `workspace_root.join("target/debug/tddy-acp-stub")`,
 *   `path.join(repoRoot, "target/debug/tddy-coder")`, `path.join(repoRoot, "target", "debug", …)`,
 *   and the two-step shape `target.join("debug/tddy-acp-stub")` where `target` was joined earlier.
 * Plain strings stay legal: `allowed_tools: target/debug/tddy-coder` config fixtures and path-parser
 * inputs are data, not a binary being located.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-test-binaries-by-profile.md (#snapshot 1/4)
 */

const REPO_ROOT = `${import.meta.dir}/..`;
const RUST = ["packages/**/*.rs"];
const SCRIPTS = ["packages/**/*.ts", "packages/**/*.tsx", "packages/**/*.js", "packages/**/*.mjs"];

const RUST_JOIN_INTO_TARGET_DEBUG = /\.join\(\s*"(?:(?:\.\.\/)*target\/debug|debug\/tddy-[a-z0-9-]+)(?:\/|")/;
const SCRIPT_JOIN_INTO_TARGET_DEBUG = /join\([^)]*["'](?:\.\.\/)*target(?:\/debug|["']\s*,\s*["']debug)/;

/** Files allowed to join into `target/debug`, each with the reason it is not locating a workspace binary. */
const ALLOWED: Record<string, string> = {
  "packages/tddy-build/whole/tests/example_workspace.rs":
    "asserts a temporary example workspace's own debug build output, not a binary of this workspace",
};

type Offence = { file: string; line: number; text: string };

function trackedFiles(pathspecs: string[]): string[] {
  return git(["ls-files", "--", ...pathspecs], REPO_ROOT)
    .split("\n")
    .filter((path) => path !== "");
}

/**
 * The lines of tracked files that have both a `join(` and a `debug`, which every forbidden join has. git reads the files
 * several at a time. One after another, a cold checkout beside other disk work took over 30 s.
 */
function candidateLines(pathspecs: string[]): Offence[] {
  try {
    return git(["grep", "-n", "-z", "-I", "-F", "-e", "join(", "--and", "-e", "debug", "--", ...pathspecs], REPO_ROOT)
      .split("\n")
      .filter((found) => found !== "")
      .map((found) => {
        const [file, line, ...text] = found.split("\0");
        return { file, line: Number(line), text: text.join("\0").trim() };
      });
  } catch (error) {
    // git grep exits 1 when nothing matches; anything else is a real failure
    if ((error as { status?: number }).status === 1) return [];
    throw error;
  }
}

function joinsIntoTargetDebug(pathspecs: string[], pattern: RegExp): Offence[] {
  return candidateLines(pathspecs).filter(({ text }) => !text.startsWith("//") && !text.startsWith("*") && pattern.test(text));
}

const notAllowed = ({ file }: Offence) => !(file in ALLOWED);

const asReport = (offences: Offence[]) => offences.map(({ file, line, text }) => `${file}:${line}  ${text}`);

describe("tests locate workspace binaries by their own profile", () => {
  test("no Rust test joins a literal target/debug path to reach a workspace binary", () => {
    // When
    const offences = joinsIntoTargetDebug(RUST, RUST_JOIN_INTO_TARGET_DEBUG).filter(notAllowed);

    // Then
    expect(trackedFiles(RUST).length).toBeGreaterThan(0);
    expect(asReport(offences)).toEqual([]);
  });

  test("no TS or JS fixture joins a literal target/debug path to reach a workspace binary", () => {
    // When
    const offences = joinsIntoTargetDebug(SCRIPTS, SCRIPT_JOIN_INTO_TARGET_DEBUG).filter(notAllowed);

    // Then
    expect(trackedFiles(SCRIPTS).length).toBeGreaterThan(0);
    expect(asReport(offences)).toEqual([]);
  });

  test("every allow-listed file still contains the pattern it is allowed", () => {
    // Given
    const allowed = Object.keys(ALLOWED);

    // When
    const stillMatching = allowed.filter(
      (file) => joinsIntoTargetDebug([file], RUST_JOIN_INTO_TARGET_DEBUG).length > 0,
    );

    // Then
    expect(stillMatching).toEqual(allowed);
  });
});
