import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/**
 * `scripts/bazel-lint.sh` is the `Rust lint` check: clippy and rustfmt over every Rust target, after
 * proving on known violations that the lint can see them.
 */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-lint.sh");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

const CANARIES = read("tools/lint-canary/canaries.txt")
  .split("\n")
  .filter((line) => line.startsWith("//"));

/** A Bazel that rejects every canary, as a lint that works does, and `violations` besides. */
const aBazelRejecting = (...violations: string[]) => aFakeBazel({ failing: [...CANARIES, ...violations] });

function lint(bazel: FakeBazel, ...args: string[]) {
  const run = spawnSync("bash", [SCRIPT, ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, stderr: run.stderr };
}

/** The builds that lint `target`. */
const buildsOf = (bazel: FakeBazel, target: string) =>
  bazel.callsOf("build").filter((call) => call.includes(target));

describe("bazel-lint.sh", () => {
  test("lints and format-checks every target in one build when none is named", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(0);
    expect(buildsOf(bazel, "//...")).toEqual([expect.arrayContaining(["--config=lint", "--config=format"])]);
  });

  test("lints only the targets it is given", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel, "//packages/tddy-core/...");

    // Then
    expect(result.status).toBe(0);
    expect(buildsOf(bazel, "//packages/tddy-core/...")).toHaveLength(1);
    expect(buildsOf(bazel, "//...")).toEqual([]);
  });

  test("a finding fails the run", () => {
    // Given
    const bazel = aBazelRejecting("//...");

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
  });

  test("a canary the lint accepts fails the run, is named, and nothing else is linted", () => {
    // Given
    const blind = CANARIES[0];
    const bazel = aFakeBazel({ failing: CANARIES.slice(1) });

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(blind);
    expect(buildsOf(bazel, "//...")).toEqual([]);
  });

  test("--fix-format rewrites the sources with the toolchain's rustfmt", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel, "--fix-format");

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("run").flat()).toContain("@rules_rust//:rustfmt");
  });
});

describe(".bazelrc", () => {
  test("the lint config denies every clippy warning", () => {
    expect(read(".bazelrc")).toMatch(/^build:lint .*clippy_flags?=-Dwarnings/m);
  });
});

describe("the Rust lint check", () => {
  test("runs scripts/bazel-lint.sh and no cargo", () => {
    // Given
    const { jobs } = Bun.YAML.parse(read(".github/workflows/ci.yml")) as {
      jobs: Record<string, { name?: string; steps?: { run?: string }[] }>;
    };

    // When
    const lintJob = Object.values(jobs).find((job) => job.name === "Rust lint");
    const commands = (lintJob?.steps ?? []).map((step) => step.run ?? "").join("\n");

    // Then
    expect(commands).toContain("scripts/bazel-lint.sh");
    expect(commands).not.toContain("cargo");
  });
});
