import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Bazel builds this repository's Rust, and its documents say so. What an agent or a new contributor
 * is told to run comes from these files, so an instruction to run cargo here is a defect. The
 * product's own documents still describe how it treats its users' cargo projects.
 */

const ROOT = join(import.meta.dir, "..");
const read = (file: string) => readFileSync(join(ROOT, file), "utf8");
const tracked = (...patterns: string[]) => {
  const listed = Bun.spawnSync(["git", "ls-files", "--", ...patterns], { cwd: ROOT });
  expect(listed.exitCode).toBe(0);
  return listed.stdout.toString().split("\n").filter((file) => file && existsSync(join(ROOT, file)));
};

/** A cargo command that compiles, tests, lints or formats. */
const CARGO_COMMAND = /\bcargo (?:\+\S+ )?(?:-\S+ )*(?:build|check|clippy|test|run|nextest|fmt|bench|tauri|llvm-cov)\b/;
const linesWith = (pattern: RegExp, files: string[]) =>
  files.flatMap((file) =>
    read(file)
      .split("\n")
      .flatMap((line, index) => (pattern.test(line) ? [`${file}:${index + 1}: ${line.trim()}`] : [])),
  );

/** Documents about the restructure engine and the analyzer, which also work on users' cargo projects. */
const ABOUT_USERS_CARGO_PROJECTS = [".agents/skills/code-restructuring/", ".agents/skills/analyze-code-issues/", ".agents/skills/jev-restructuring/"];
/** The migration's lessons say what cargo did where Bazel had to match it. */
const HISTORY = [".agents/skills/migration-to-bazel/SKILL.md"];

const instructions = () =>
  tracked("AGENTS.md", "README.md", ".agents", ".cursor/rules", "docs/dev/guides", "packages/*/README.md").filter(
    // A fixture's README says how to rebuild the fixture, which is a workspace of its own.
    (file) => /\.(md|mdc)$/.test(file) && !file.includes("/fixtures/") && !HISTORY.includes(file) && !ABOUT_USERS_CARGO_PROJECTS.some((directory) => file.startsWith(directory)),
  );

describe("the documents name Bazel as what builds Rust here", () => {
  test("no instruction tells anyone to build, test, lint or format with cargo", () => {
    // When
    const files = instructions();

    // Then
    expect(files).toContain("AGENTS.md");
    expect(files).toContain(".agents/commands/green.md");
    expect(linesWith(CARGO_COMMAND, files)).toEqual([]);
  });

  test("AGENTS.md's gate table names the Bazel commands", () => {
    // When
    const agents = read("AGENTS.md");

    // Then
    for (const command of ["./test -p <pkg>", "scripts/bazel-lint.sh //packages/<pkg>:all", "scripts/bazel-lint.sh --fix-format"]) {
      expect(agents).toContain(command);
    }
  });

  test("nothing calls cargo the build of record", () => {
    expect(linesWith(/cargo (?:is|stays|remains)(?: still)? the build of record|cargo as the build of record/i, [...instructions(), ...HISTORY, ...tracked("docs/ft/build/*.md", ".github/workflows/*.yml")])).toEqual([]);
  });

  test("nothing sends a reader to #forcebazel or to the checks that are gone", () => {
    expect(linesWith(/#forcebazel|Rust e2e tests|Rust compile timings|Cache feed|nextest/, [...instructions(), ...tracked("docs/ft/build/*.md")])).toEqual([]);
  });

  test("the Bazel guide says how to add and upgrade a crate without a cargo build", () => {
    // When
    const guide = read("docs/dev/guides/bazel.md");

    // Then
    expect(guide).toMatch(/^## Adding or upgrading a crate$/m);
  });
});

describe("the nix shell carries no second way to build", () => {
  const flake = () => read("flake.nix");

  test("it ships no nextest, no Tauri CLI for cargo and no llvm tools", () => {
    expect(flake()).not.toMatch(/cargo-nextest|cargo-tauri|llvm-tools/);
  });

  test("its Rust, which rust-analyzer uses, is the version Bazel pins", () => {
    // Given
    const pinned = read("MODULE.bazel").match(/rust\.toolchain\([^)]*versions = \["([^"]+)"\]/s)?.[1];

    // When
    const shell = flake().match(/rust-bin\.stable\."([^"]+)"/)?.[1];

    // Then
    expect(pinned).toBeDefined();
    expect(shell).toBe(pinned!);
  });
});
