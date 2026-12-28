import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Change, Graph, Rule } from "./bazel-affected";
import { OWN_FILES, RIG_FILES, e2eScope, releasePrograms, releaseScope, selection } from "./release-scope";

/** Which pull requests build the release binaries: those whose change reaches one of them, or the check itself. */

const ROOT = join(import.meta.dir, "..");
const rule = (label: string, kind: string, inputs: string[], tags: string[] = []): Rule => ({ label, kind, tags, inputs });

/** A library that a shipped program uses, a program that is not shipped, a crate nothing uses, and an e2e rig that starts the shipped program. */
const GRAPH: Graph = {
  packages: ["", "packages/core", "packages/app", "packages/stub", "packages/lonely", "packages/e2e"],
  rules: [
    rule("//packages/core:core", "rust_library", ["//packages/core:src/lib.rs"]),
    rule("//packages/core:test-shape", "rust_test", ["//packages/core:tests/shape.rs", "//packages/core:core"]),
    rule("//packages/app:bin-app", "rust_binary", ["//packages/app:src/main.rs", "//packages/core:core"]),
    rule("//packages/stub:bin-stub", "rust_binary", ["//packages/stub:src/main.rs"]),
    rule("//packages/lonely:lonely", "rust_library", ["//packages/lonely:src/lib.rs"]),
    rule("//packages/e2e:screen", "rust_library", ["//packages/e2e:src/screen.rs"]),
    rule("//packages/e2e:test-terminal", "rust_test", ["//packages/e2e:tests/terminal.rs", "//packages/e2e:screen", "//packages/app:bin-app"], ["e2e"]),
  ],
};
const PROGRAMS = ["//packages/app:bin-app"];
const modified = (path: string): Change => ({ status: "M", path });

describe("the pull requests that build the release binaries", () => {
  test.each([
    ["a shipped program itself", "packages/app/src/main.rs"],
    ["a library a shipped program uses", "packages/core/src/lib.rs"],
    ["something that can change every target", "Cargo.lock"],
    ["the workflow of the check", ".github/workflows/release-e2e.yml"],
    ["the list of what is shipped", "install"],
  ])("%s changed: they are built", (_, path) => {
    expect(releaseScope([modified(path)], GRAPH, PROGRAMS)).toBe(true);
  });

  test.each([
    ["a program that is not shipped", "packages/stub/src/main.rs"],
    ["a library no shipped program uses", "packages/lonely/src/lib.rs"],
    ["a test of a library a shipped program uses", "packages/core/tests/shape.rs"],
    ["a document", "docs/dev/guides/ci.md"],
  ])("only %s changed: they are not", (_, path) => {
    expect(releaseScope([modified(path)], GRAPH, PROGRAMS)).toBe(false);
  });

  test("one change that reaches a program is enough", () => {
    const changes = [modified("docs/dev/guides/ci.md"), modified("packages/core/src/lib.rs")];

    expect(releaseScope(changes, GRAPH, PROGRAMS)).toBe(true);
  });

  test("the programs are every binary the snapshot packs: the sets `release` and `dist`, and echo_server", () => {
    // Given
    const table = [
      "# name\tlabel\tsets",
      "tddy-coder\t//packages/tddy-coder-cli:bin-tddy-coder\tdist,release",
      "tddy-sandbox-app\t//packages/tddy-sandbox-app:bin-tddy-sandbox-app\trelease",
      "only-dist\t//packages/only:dist\tdist",
      "examples/echo_server\t//packages/compat:echo_server\tfixtures",
      "tddy-desktop\t//packages/tddy-desktop/src-tauri:app\tdesktop",
    ].join("\n");

    // Then
    expect(releasePrograms(table)).toEqual([
      "//packages/tddy-coder-cli:bin-tddy-coder",
      "//packages/tddy-sandbox-app:bin-tddy-sandbox-app",
      "//packages/only:dist",
      "//packages/compat:echo_server",
    ]);
  });

  test("the repository's own table names the 12 release binaries and echo_server", () => {
    const programs = releasePrograms(readFileSync(join(ROOT, "bazel/binaries.tsv"), "utf8"));

    expect(programs).toHaveLength(13);
    expect(programs).toContain("//packages/tddy-daemon:bin-tddy-daemon");
  });

  test("every file a check is made of exists", () => {
    expect([...OWN_FILES, ...RIG_FILES].filter((path) => !existsSync(join(ROOT, path)))).toEqual([]);
  });
});

describe("the pull requests that build the e2e rigs", () => {
  test.each([
    ["a rig itself", "packages/e2e/tests/terminal.rs"],
    ["the code of a rig", "packages/e2e/src/screen.rs"],
    ["the program a rig starts", "packages/app/src/main.rs"],
    ["a library of the program a rig starts", "packages/core/src/lib.rs"],
    ["something that can change every target", "Cargo.lock"],
    ["the workflow of the check", ".github/workflows/release-e2e.yml"],
    ["the script that builds them", "scripts/bazel-e2e.sh"],
  ])("%s changed: they are built", (_, path) => {
    expect(e2eScope([modified(path)], GRAPH)).toBe(true);
  });

  test.each([
    ["a program no rig starts", "packages/stub/src/main.rs"],
    ["a test that is no rig", "packages/core/tests/shape.rs"],
    ["what `Release build` alone is made of", "scripts/stage-release-set.sh"],
    ["a document", "docs/dev/guides/ci.md"],
  ])("only %s changed: they are not", (_, path) => {
    expect(e2eScope([modified(path)], GRAPH)).toBe(false);
  });

  test("a changed rig alone does not reach the release binaries, but they are built for it to run against", () => {
    const changes = [modified("packages/e2e/tests/terminal.rs")];

    expect(releaseScope(changes, GRAPH, PROGRAMS)).toBe(false);
    expect(selection(changes, GRAPH, PROGRAMS)).toMatchObject({ release: true, e2e: true });
  });

  test("a change that reaches a release binary no rig starts builds no rig", () => {
    expect(selection([modified("scripts/stage-release-set.sh")], GRAPH, PROGRAMS)).toMatchObject({ release: true, e2e: false });
  });

  test("a change to what starts the LiveKit server of the e2e tests runs them", () => {
    const files = ["scripts/bazel-livekit.sh", "scripts/livekit-ci-server.sh", "scripts/dev-livekit.sh", ".config/livekit-server.image"];

    expect(files.filter((path) => !e2eScope([modified(path)], GRAPH))).toEqual([]);
  });
});

test("the command answers both questions, one line each", () => {
  // Given: this commit against itself has no change
  const dir = mkdtempSync(join(tmpdir(), "release-scope-"));
  const query = join(dir, "query.jsonl");
  writeFileSync(query, "");

  // When
  const { status, stdout } = spawnSync(process.execPath, [join(ROOT, "scripts/release-scope.ts"), "--master", "HEAD", "--head", "HEAD", "--query", query], { cwd: ROOT, encoding: "utf8" });
  rmSync(dir, { recursive: true, force: true });

  // Then
  expect({ status, stdout }).toEqual({ status: 0, stdout: "release=false\ne2e=false\n" });
});
