import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/** The `Bazel` check is the sum of its shards, and each shard says which Rust tests it ran. */

type Step = { id?: string; if?: string; uses?: string; run?: string; with?: Record<string, unknown> };
type Job = {
  name?: string;
  if?: string;
  needs?: string | string[];
  strategy?: { "fail-fast"?: boolean; matrix?: { shard?: number[] } };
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
    const sum = Object.values(jobs()).find((job) => job.name === "Bazel");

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

  test("saves the Bazel cache from one place", () => {
    // Given
    const [, sharded] = shards();

    // When
    const saves = Object.values(jobs())
      .flatMap(stepsOf)
      .filter((step) => (step.uses ?? "").startsWith("actions/cache/save"));

    // Then
    expect(saves).toHaveLength(1);
    expect(stepsOf(sharded).filter((step) => (step.uses ?? "").startsWith("actions/cache/restore"))).toHaveLength(1);
  });
});
