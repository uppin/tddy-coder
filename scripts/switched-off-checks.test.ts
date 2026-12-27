import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Since 2026-12-27 CI runs only `Rust lint` (operator). The other checks stay in the workflows and run only in a
 * manual run that asks for them; the plan to bring them back is the todo file below. A PR that switches a check
 * back on takes it out of SWITCHED_OFF here.
 */

const ROOT = join(import.meta.dir, "..");
const PLAN = "docs/dev/todo/2026-12-27-ci-runs-only-the-rust-lint.md";
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

type Job = { name?: string; needs?: string | string[]; if?: string; steps?: { run?: string }[] };
type Workflow = { on: Record<string, { inputs?: Record<string, { default?: unknown }> } | null>; jobs: Record<string, Job> };
const workflow = (file: string) => Bun.YAML.parse(read(`.github/workflows/${file}`)) as Workflow;

const SWITCH = "inputs.disabled_checks";
/** The jobs that run only when asked for, by workflow. */
const SWITCHED_OFF: Record<string, string[]> = {
  "bazel.yml": ["bazel-select", "bazel-shard", "bazel-release-check", "bazel-cache", "bazel", "bazel-cache-retention"],
  "ci.yml": Object.keys(workflow("ci.yml").jobs).filter((key) => key !== "rust-build-placeholder"),
  "storybook.yml": ["gate", "build"],
  "web.yml": ["gate", "build", "lint", "tests"],
};
const PLACEHOLDERS = [
  ["bazel.yml", "rust-tests-placeholder", "Rust tests"],
  ["ci.yml", "rust-build-placeholder", "Rust build"],
];

/** Whether a job is off in an ordinary run: by its own condition, or because a job it needs is. */
function isOff(jobs: Record<string, Job>, key: string): boolean {
  const { if: condition = "", needs = [] } = jobs[key];
  if (/^(\$\{\{ )?inputs\.disabled_checks( |$)/.test(condition)) return true;
  // `always()` and `!cancelled()` run a job whose need was skipped.
  return !/always\(\)|!cancelled\(\)/.test(condition) && [needs].flat().some((need) => isOff(jobs, need));
}

describe("the checks that are switched off", () => {
  test.each(Object.entries(SWITCHED_OFF))("%s runs them only in a manual run that asks for them", (file, keys) => {
    // When
    const { on, jobs } = workflow(file);

    // Then
    expect(on.workflow_dispatch?.inputs?.disabled_checks?.default).toBe(false);
    for (const key of keys.filter((key) => key !== "bazel-cache-retention")) expect([key, isOff(jobs, key)]).toEqual([key, true]);
  });

  test("the cache retention job follows the cache job, which saves nothing while it is off", () => {
    expect(workflow("bazel.yml").jobs["bazel-cache-retention"].if).toContain("needs.bazel-cache.outputs.saved == 'true'");
  });

  test("Rust lint is the only real check left: nothing else runs on a pull request or a push", () => {
    // When
    const left = Object.keys(SWITCHED_OFF).flatMap((file) =>
      Object.keys(workflow(file).jobs).filter((key) => !SWITCHED_OFF[file].includes(key)).map((key) => `${file}:${key}`),
    );

    // Then
    expect(left.sort()).toEqual(["bazel.yml:bazel-lint", "bazel.yml:gate", "bazel.yml:rust-tests-placeholder", "ci.yml:rust-build-placeholder"]);
  });

  test.each(PLACEHOLDERS)("%s has a placeholder %s for the required check %s, which says that it proves nothing", (file, key, name) => {
    // When
    const { jobs } = workflow(file);
    const run = jobs[key].steps?.map((step) => step.run ?? "").join("\n") ?? "";

    // Then
    expect(jobs[key].name).toBe(name);
    expect(jobs[key].if).toBe(`\${{ !${SWITCH} }}`);
    expect(run).toMatch(/^echo "::warning .*The operator disabled this check on 2026-12-27/);
    // and the real job of that name never runs beside it
    const real = Object.entries(jobs).filter(([other, job]) => other !== key && job.name === name);
    expect(real).toHaveLength(1);
    expect(isOff(jobs, real[0][0])).toBe(true);
  });

  test("a push to master publishes no snapshot", () => {
    expect(workflow("snapshot.yml").jobs.publish.if).toMatch(/\(\s*false &&\s*github\.event\.workflow_run\.conclusion == 'success'/);
  });

  test("each workflow with something off names the plan to bring it back, and the plan names each workflow", () => {
    // Given
    expect(existsSync(join(ROOT, PLAN))).toBe(true);
    const plan = read(PLAN);

    // Then
    for (const file of [...Object.keys(SWITCHED_OFF), "snapshot.yml"]) {
      expect(read(`.github/workflows/${file}`)).toContain(PLAN);
      expect(plan).toContain(file);
    }
    expect(readdirSync(join(ROOT, ".github/workflows"))).toContain("vm-tests.yml");
    expect(plan).toContain("vm-tests.yml");
  });
});
