import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/**
 * Pull requests build what master ships. Master once broke on code that compiles only with debug
 * assertions, after every PR check had passed, because the checks built nothing but debug.
 */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-release-check.sh");
const CANARY = "//tools/release-canary:debug-only-call";
const CORE = "//packages/tddy-core:tddy-core";
const TOOLS = "//packages/tddy-tools-cli:bin-tddy-tools";

/** `bazel`, where each target of `broken` builds in the default configuration and fails with `-c opt`. */
function failingInRelease(bazel: FakeBazel, ...broken: string[]): FakeBazel {
  const launcher = join(mkdtempSync(join(tmpdir(), "release-bazel-")), "bazel");
  writeFileSync(
    launcher,
    [
      "#!/bin/bash",
      `'${bazel.env.TDDY_BAZEL}' "$@" || exit`,
      'case " $* " in *" -c opt "*) ;; *) exit 0 ;; esac',
      `for a in "$@"; do case "$a" in ${broken.map((target) => `'${target}'`).join("|")}) exit 1 ;; esac; done`,
      "exit 0",
      "",
    ].join("\n"),
  );
  chmodSync(launcher, 0o755);
  return { ...bazel, env: { TDDY_BAZEL: launcher } };
}

function aSelectionOf(...lines: string[]): string {
  const file = join(mkdtempSync(join(tmpdir(), "selection-")), "affected.txt");
  writeFileSync(file, lines.map((line) => `${line}\n`).join(""));
  return file;
}

function check(bazel: FakeBazel, selection: string) {
  const run = spawnSync("bash", [SCRIPT, selection], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, stderr: run.stderr };
}

const isRelease = (call: string[]) => call.join(" ").includes("-c opt");
const buildsOf = (bazel: FakeBazel, target: string) =>
  bazel.callsOf("build").filter((call) => call.includes(target));

describe("bazel-release-check.sh", () => {
  test("builds the selected libraries and binaries together, as master ships them", () => {
    // Given
    const bazel = failingInRelease(aFakeBazel(), CANARY);

    // When
    const result = check(bazel, aSelectionOf(`build ${CORE}`, `build ${TOOLS}`));

    // Then
    expect(result.status).toBe(0);
    expect(buildsOf(bazel, CORE)).toHaveLength(1);
    expect(buildsOf(bazel, CORE)[0]).toContain(TOOLS);
    expect(isRelease(buildsOf(bazel, CORE)[0])).toBe(true);
  });

  test("leaves the tests of the selection out", () => {
    // Given
    const bazel = failingInRelease(aFakeBazel(), CANARY);
    const tests = [
      "//packages/tddy-core:tddy-core-unit",
      "//packages/tddy-vm:tddy-vm-unit",
      "//packages/tddy-ssh:tddy-ssh-unit",
    ];

    // When
    const result = check(
      bazel,
      aSelectionOf(`build ${CORE}`, `test ${tests[0]}`, `qemu-test ${tests[1]}`, `nonhermetic-test host-tools ${tests[2]}`),
    );

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls().flat()).not.toContain(tests[0]);
    expect(bazel.calls().flat()).not.toContain(tests[1]);
    expect(bazel.calls().flat()).not.toContain(tests[2]);
  });

  test("a target that breaks only in a release build fails the run", () => {
    // Given
    const bazel = failingInRelease(aFakeBazel(), CANARY, TOOLS);

    // When
    const result = check(bazel, aSelectionOf(`build ${CORE}`, `build ${TOOLS}`));

    // Then
    expect(result.status).toBe(1);
  });

  test("a release build that accepts the canary fails the run, names it, and builds nothing else", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = check(bazel, aSelectionOf(`build ${CORE}`));

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(CANARY);
    expect(buildsOf(bazel, CORE)).toEqual([]);
  });

  test("a canary that builds in no configuration proves nothing, so it fails the run", () => {
    // Given
    const bazel = aFakeBazel({ failing: [CANARY] });

    // When
    const result = check(bazel, aSelectionOf(`build ${CORE}`));

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(CANARY);
    expect(buildsOf(bazel, CORE)).toEqual([]);
  });

  test("a selection with only tests builds nothing for release and passes", () => {
    // Given
    const bazel = failingInRelease(aFakeBazel(), CANARY);

    // When
    const result = check(bazel, aSelectionOf("test //packages/tddy-core:tddy-core-unit"));

    // Then
    expect(result.status).toBe(0);
    expect(buildsOf(bazel, "//packages/tddy-core:tddy-core-unit")).toEqual([]);
  });
});

describe("the Bazel check", () => {
  test("cannot pass on a pull request whose release build failed", () => {
    // Given
    const { jobs } = Bun.YAML.parse(readFileSync(join(ROOT, ".github/workflows/bazel.yml"), "utf8")) as {
      jobs: Record<string, { name?: string; if?: string; needs?: string | string[]; steps?: { run?: string }[] }>;
    };

    // When
    const release = Object.entries(jobs).find(([, job]) =>
      (job.steps ?? []).some((step) => (step.run ?? "").includes("scripts/bazel-release-check.sh")),
    );
    const sum = Object.values(jobs).find((job) => job.name === "Rust tests");

    // Then
    expect(release).toBeDefined();
    expect(release?.[1].if ?? "").not.toContain("push");
    expect([sum?.needs].flat()).toContain(release?.[0]);
  });
});
