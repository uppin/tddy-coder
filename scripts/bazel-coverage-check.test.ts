import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aFakeBazel } from "./fixtures/fake-bazel";

/**
 * The Bazel check captures one crate's coverage for real, with a `tddy-tools` it built. The unit tests of the
 * capture stand a fake in for Bazel; this script is what runs the real build, harnesses and llvm tools.
 */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-coverage-check.ts");
const CRATE = "//packages/tddy-code-analysis";
const UNIT = `${CRATE}:tddy-code-analysis-unit`;
const INTEGRATION = `${CRATE}:test-fs_port`;
const SOURCE = join(ROOT, "packages/tddy-code-analysis/src/coverage.rs");

type Capture = {
  /** The harness and verdict of each captured test. */
  tests?: [spec: string, status: string][];
  /** The file the coverage names. */
  source?: string;
  joined?: number;
  captureExit?: number;
};

/** A `tddy-tools` that writes the artifacts of `capture` instead of measuring anything. */
function aToolsBinary({
  tests = [[UNIT, "passed"], [INTEGRATION, "passed"]],
  source = SOURCE,
  joined = 40,
  captureExit = 0,
}: Capture): string {
  const coverage = JSON.stringify({ [source]: { regions: [], functions: [{ name: "f", line: 1, count: 1 }] } });
  return [
    "#!/bin/bash",
    'operation="$2"',
    'while [[ $# -gt 0 ]]; do [[ "$1" == --coverage-dir ]] && dir="$2"; shift; done',
    'if [[ "$operation" == report ]]; then',
    `  echo "CRAP join: 80.0% (${joined} matched / 50 instrumented, 10 unmatched)" >&2`,
    "  exit 0",
    "fi",
    'mkdir -p "$dir/per-test"',
    `echo '${coverage}' > "$dir/rust-coverage-final.json"`,
    ...tests.map(
      ([spec, status], index) => `echo '${JSON.stringify({ spec, status, name: "t" })}' > "$dir/per-test/${index}.meta.json"`,
    ),
    `exit ${captureExit}`,
    "",
  ].join("\n");
}

/** A shard's share of the selection, as scripts/bazel-shards.ts writes it. */
function aShareThatBuilds(...labels: string[]): string {
  const list = join(mkdtempSync(join(tmpdir(), "coverage-share-")), "bazel-shard.txt");
  writeFileSync(list, labels.map((label) => `build ${label}\n`).join(""));
  return list;
}

function check(capture: Capture = {}, ...args: string[]) {
  const bazel = aFakeBazel({ built: { "packages/tddy-tools-cli/tddy-tools-cli": aToolsBinary(capture) } });
  const run = spawnSync(process.execPath, [SCRIPT, ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, stdout: run.stdout, stderr: run.stderr, bazel };
}

describe("bazel-coverage-check.ts", () => {
  test("passes a capture of both kinds of harness whose sources are named by their repository paths", () => {
    // When
    const { status, stderr, bazel } = check();

    // Then
    expect({ status, stderr: status === 0 ? "" : stderr }).toEqual({ status: 0, stderr: "" });
    expect(bazel.callsOf("build")).toEqual([["build", "//packages/tddy-tools-cli:tddy-tools-cli"]]);
  });

  test("captures on the shard whose share builds tddy-tools", () => {
    // Given
    const share = aShareThatBuilds("//packages/tddy-tools-cli:tddy-tools-cli");

    // When
    const { status, stdout } = check({}, "--shard", share);

    // Then
    expect(status).toBe(0);
    expect(stdout).toContain("the Bazel capture of packages/tddy-code-analysis holds");
  });

  test("builds nothing on a shard whose share does not build tddy-tools", () => {
    // Given
    const share = aShareThatBuilds("//packages/tddy-core:tddy-core");

    // When
    const { status, stdout, bazel } = check({}, "--shard", share);

    // Then
    expect(status).toBe(0);
    expect(stdout).toContain("the shard that does runs the capture");
    expect(bazel.calls()).toEqual([]);
  });

  test("fails a capture in which a test failed, naming its harness", () => {
    // When
    const { status, stderr } = check({ tests: [[UNIT, "passed"], [INTEGRATION, "failed"]] });

    // Then
    expect(status).toBe(1);
    expect(stderr).toContain(`a test of ${INTEGRATION} failed`);
  });

  test("fails a capture that ran no integration harness", () => {
    // When
    const { status, stderr } = check({ tests: [[UNIT, "passed"]] });

    // Then
    expect(status).toBe(1);
    expect(stderr).toContain("no test of an integration harness");
  });

  test("fails a capture that names its sources by anything but their repository paths", () => {
    // When
    const { status, stderr } = check({ source: "packages/tddy-code-analysis/src/coverage.rs" });

    // Then
    expect(status).toBe(1);
    expect(stderr).toContain(`no function of ${SOURCE} was entered`);
  });

  test("fails a report that joins no function to its complexity", () => {
    // When
    const { status, stderr } = check({ joined: 0 });

    // Then
    expect(status).toBe(1);
    expect(stderr).toContain("the report joined no function");
  });

  test("fails when the capture itself fails", () => {
    // When
    const { status, stderr } = check({ captureExit: 3 });

    // Then
    expect(status).toBe(1);
    expect(stderr).toContain("analyze coverage exited 3");
  });
});

describe("the Bazel check", () => {
  test("captures a crate's coverage on a shard, after that shard built its share", () => {
    // Given
    const { jobs } = Bun.YAML.parse(readFileSync(join(ROOT, ".github/workflows/bazel.yml"), "utf8")) as {
      jobs: Record<string, { name?: string; needs?: string | string[]; steps?: { run?: string; if?: string; "timeout-minutes"?: number }[] }>;
    };

    // When
    const shard = (jobs["bazel-shard"]?.steps ?? []).map((step) => step.run ?? "");
    const building = shard.findIndex((run) => run.includes("scripts/bazel-acceptance.sh"));
    const capturing = shard.findIndex((run) =>
      /scripts\/bazel-coverage-check\.ts --shard "\$RUNNER_TEMP\/bazel-shard\.txt"/.test(run),
    );
    const condition = jobs["bazel-shard"]?.steps?.[capturing]?.if;
    const limit = jobs["bazel-shard"]?.steps?.[capturing]?.["timeout-minutes"];
    const sum = Object.values(jobs).find((job) => job.name === "Rust tests");

    // Then
    expect(building).toBeGreaterThanOrEqual(0);
    expect(capturing).toBeGreaterThan(building);
    expect(condition).toContain("!cancelled()");
    expect(limit).toBeGreaterThan(0);
    expect([sum?.needs].flat()).toContain("bazel-shard");
  });
});
