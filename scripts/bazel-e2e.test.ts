import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** The e2e rigs, built apart from the program they start: `scripts/bazel-e2e.sh build`. */

const ROOT = join(import.meta.dir, "..");
const RIGS = ["//packages/tddy-e2e/coder:test-own_terminal", "//packages/tddy-e2e/screen:test-resize_encoding"];
const PROGRAM = "//packages/tddy-coder-cli:bin-tddy-coder";

function run(bazel: FakeBazel, ...args: string[]) {
  const { status, stderr } = spawnSync("bash", [join(import.meta.dir, "bazel-e2e.sh"), ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status, stderr };
}

describe("bazel-e2e.sh build", () => {
  test("builds every test tagged `e2e`, and the git stand-in they start, the way the release binaries are built", () => {
    // Given
    const bazel = aFakeBazel({ prints: { query: `${RIGS.join("\n")}\n` } });

    // When
    const { status } = run(bazel, "build");

    // Then
    expect(status).toBe(0);
    expect(bazel.callsOf("query").flat().join(" ")).toContain('attr(tags, "\\be2e\\b", tests(//packages/...))');
    const [build, ...others] = bazel.callsOf("build");
    expect(others).toEqual([]);
    expect(build).toEqual(expect.arrayContaining(["-c", "opt", ...RIGS, "//packages/tddy-git-stub:bin-tddy-git-stub"]));
  });

  test("leaves out what a rig only starts, so the program under test is not built here", () => {
    // Given
    const bazel = aFakeBazel({ prints: { query: `${RIGS.join("\n")}\n` } });

    // When
    run(bazel, "build");

    // Then: Bazel builds the runfiles of a named target through this output group
    const [build] = bazel.callsOf("build");
    expect(build).toContain("--output_groups=-_hidden_top_level_INTERNAL_");
    expect(build).not.toContain(PROGRAM);
  });

  test.each([
    ["no test has the tag", { prints: { query: "" } }],
    ["the query fails", { prints: { query: `${RIGS[0]}\n` }, exits: { query: 7 } }],
  ])("%s: fails and builds nothing", (_, answers) => {
    // Given
    const bazel = aFakeBazel(answers);

    // When
    const { status } = run(bazel, "build");

    // Then
    expect(status).not.toBe(0);
    expect(bazel.callsOf("build")).toEqual([]);
  });

  test("a failed build fails", () => {
    const bazel = aFakeBazel({ prints: { query: `${RIGS[0]}\n` }, failing: [RIGS[0]] });

    expect(run(bazel, "build").status).not.toBe(0);
  });

  test.each([[[]], [["test-everything"]], [["build", "//packages/x:y"]]])("refuses the arguments %p", (args) => {
    // Given
    const bazel = aFakeBazel();

    // When
    const { status, stderr } = run(bazel, ...args);

    // Then
    expect(status).toBe(2);
    expect(stderr).toContain("usage: scripts/bazel-e2e.sh build");
    expect(bazel.calls()).toEqual([]);
  });
});
