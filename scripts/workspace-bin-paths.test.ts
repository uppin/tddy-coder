import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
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

const RUST_JOIN_INTO_TARGET_DEBUG = /\.join\(\s*"(?:(?:\.\.\/)*target\/debug|debug\/tddy-[a-z0-9-]+)(?:\/|")/;
const SCRIPT_JOIN_INTO_TARGET_DEBUG = /join\([^)]*["'](?:\.\.\/)*target(?:\/debug|["']\s*,\s*["']debug)/;

/** Files allowed to join into `target/debug`, each with the reason it is not locating a workspace binary. */
const ALLOWED: Record<string, string> = {
  "packages/tddy-build-rust/tests/example_workspace.rs":
    "asserts a temporary example workspace's own debug build output, not a binary of this workspace",
};

type Offence = { file: string; line: number; text: string };

function trackedFiles(pathspecs: string[]): string[] {
  return git(["ls-files", "--", ...pathspecs], REPO_ROOT)
    .split("\n")
    .filter((path) => path !== "");
}

function joinsIntoTargetDebug(files: string[], pattern: RegExp): Offence[] {
  return files.flatMap((file) =>
    readFileSync(`${REPO_ROOT}/${file}`, "utf8")
      .split("\n")
      .map((text, index) => ({ file, line: index + 1, text: text.trim() }))
      .filter(({ text }) => !text.startsWith("//") && !text.startsWith("*") && pattern.test(text)),
  );
}

const rustFiles = () => trackedFiles(["packages/**/*.rs"]);
const scriptFiles = () => trackedFiles(["packages/**/*.ts", "packages/**/*.tsx", "packages/**/*.js", "packages/**/*.mjs"]);

const asReport = (offences: Offence[]) => offences.map(({ file, line, text }) => `${file}:${line}  ${text}`);

describe("tests locate workspace binaries by their own profile", () => {
  test("no Rust test joins a literal target/debug path to reach a workspace binary", () => {
    // Given
    const files = rustFiles().filter((file) => !(file in ALLOWED));

    // When
    const offences = joinsIntoTargetDebug(files, RUST_JOIN_INTO_TARGET_DEBUG);

    // Then
    expect(files.length).toBeGreaterThan(0);
    expect(asReport(offences)).toEqual([]);
    // Reading every tracked Rust file has outlasted bun's 5 s default on a loaded host.
  }, 30_000);

  test("no TS or JS fixture joins a literal target/debug path to reach a workspace binary", () => {
    // Given
    const files = scriptFiles().filter((file) => !(file in ALLOWED));

    // When
    const offences = joinsIntoTargetDebug(files, SCRIPT_JOIN_INTO_TARGET_DEBUG);

    // Then
    expect(files.length).toBeGreaterThan(0);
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
