import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Change, Graph, Rule } from "./bazel-affected";
import { OWN_FILES, releasePrograms, releaseScope } from "./release-scope";

/** Which pull requests build the release binaries: those whose change reaches one of them, or the check itself. */

const ROOT = join(import.meta.dir, "..");
const rule = (label: string, kind: string, inputs: string[]): Rule => ({ label, kind, tags: [], inputs });

/** A library that a shipped program uses, a program that is not shipped, and a crate nothing uses. */
const GRAPH: Graph = {
  packages: ["", "packages/core", "packages/app", "packages/stub", "packages/lonely"],
  rules: [
    rule("//packages/core:core", "rust_library", ["//packages/core:src/lib.rs"]),
    rule("//packages/core:test-shape", "rust_test", ["//packages/core:tests/shape.rs", "//packages/core:core"]),
    rule("//packages/app:bin-app", "rust_binary", ["//packages/app:src/main.rs", "//packages/core:core"]),
    rule("//packages/stub:bin-stub", "rust_binary", ["//packages/stub:src/main.rs"]),
    rule("//packages/lonely:lonely", "rust_library", ["//packages/lonely:src/lib.rs"]),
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

  test("every file the check is made of exists", () => {
    expect(OWN_FILES.filter((path) => !existsSync(join(ROOT, path)))).toEqual([]);
  });
});
