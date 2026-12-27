import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/** The `Rust tests` check is the sum of its shards, and each shard says which Rust tests it ran. */

type Step = { id?: string; if?: string; uses?: string; run?: string; with?: Record<string, unknown> };
type Job = {
  name?: string;
  if?: string;
  needs?: string | string[];
  strategy?: { "fail-fast"?: boolean; matrix?: { shard?: number[] } };
  permissions?: Record<string, string>;
  steps?: Step[];
};

const WORKFLOW = join(import.meta.dir, "..", ".github", "workflows", "bazel.yml");
const jobs = () => (Bun.YAML.parse(readFileSync(WORKFLOW, "utf8")) as { jobs: Record<string, Job> }).jobs;

/** The job that runs the shards, by its key in the workflow. */
function shards(): [string, Job] {
  const sharded = Object.entries(jobs()).filter(([, job]) => job.strategy?.matrix?.shard !== undefined);
  expect(sharded).toHaveLength(1);
  return sharded[0];
}
const stepsOf = (job: Job) => job.steps ?? [];

describe("the Bazel check", () => {
  test("runs its selection in several shards and lets each finish", () => {
    // When
    const [, job] = shards();

    // Then
    expect(job.strategy?.matrix?.shard?.length).toBeGreaterThan(1);
    expect(job.strategy?.["fail-fast"]).toBe(false);
    expect(stepsOf(job).map((step) => step.run ?? "").join("\n")).toContain("scripts/bazel-shards.ts");
  });

  test("passes only when every shard succeeded, also when one was cancelled", () => {
    // Given
    const [key] = shards();

    // When
    const sum = jobs().bazel;

    // Then
    expect([sum?.needs].flat()).toContain(key);
    expect(sum?.if).toContain("always()");
    expect(stepsOf(sum ?? {}).map((step) => step.run ?? "").join("\n")).toContain("success");
  });

  test("publishes a per-test report from every shard", () => {
    // When
    const [, job] = shards();
    const report = stepsOf(job).find((step) => (step.uses ?? "").startsWith("mikepenz/action-junit-report"));

    // Then
    expect(stepsOf(job).map((step) => step.run ?? "").join("\n")).toContain("scripts/bazel-junit.ts");
    expect(report?.with?.require_tests).not.toBe(true); // an empty shard has no tests to report
  });

  test("makes no check run of its own, which GitHub would file under whichever workflow it picked", () => {
    // When
    const [, job] = shards();
    const report = stepsOf(job).find((step) => (step.uses ?? "").startsWith("mikepenz/action-junit-report"));

    // Then: annotations on the shard job itself, and no token that could make a check
    expect(report?.with?.annotate_only).toBe(true);
    expect(report?.with?.fail_on_failure).toBe(true);
    expect(job.permissions?.checks).toBeUndefined();
  });

  test("leaves each shard's counts and failures as an artifact of the run", () => {
    // When
    const [, job] = shards();
    const upload = stepsOf(job).find((step) => String(step.with?.name ?? "").startsWith("bazel-report-"));

    // Then
    expect(stepsOf(job).map((step) => step.run ?? "").join("\n")).toContain("--summary");
    expect(upload?.uses).toContain("actions/upload-artifact");
    expect(upload?.with?.name).toBe("bazel-report-${{ matrix.shard }}");
  });

  test("reports on a red shard, and not on one that never took its share", () => {
    // Given
    const [, job] = shards();
    const split = stepsOf(job).findIndex((step) => step.id === "shard");

    // When
    const after = stepsOf(job).slice(split + 1).filter((step) => (step.if ?? "").includes("!cancelled()"));

    // Then: a step that never ran has no outputs, and no output is not '0'
    expect(after.length).toBeGreaterThan(0);
    for (const step of after) expect(step.if).toContain("steps.shard.outcome == 'success'");
  });

  test("saves the downloads once, what was compiled once, and the results of the lint and of the tests", () => {
    // Given
    const [, sharded] = shards();

    // When
    const saves = Object.values(jobs())
      .flatMap(stepsOf)
      .filter((step) => (step.uses ?? "").startsWith("actions/cache/save"));

    // Then
    expect(saves.map((step) => step.with?.path).sort()).toEqual(["~/.cache/bazel-changed", "~/.cache/bazel-repository-cache", "~/.cache/bazel-results", "~/.cache/bazel-results"]);
    expect(stepsOf(sharded).filter((step) => (step.uses ?? "").startsWith("actions/cache/restore"))).toHaveLength(1);
  });
});
