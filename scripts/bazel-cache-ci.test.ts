import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The Bazel CI cache in the workflow: Bazel's repository cache (downloads); CI keeps no disk cache.
 * `master` pushes build everything and are the only runs that save; every run restores the newest entry
 * of its os/arch; the save is trimmed and capped first; and a separate job — the only one holding
 * `actions: write` — deletes the previous entries after a save.
 *
 * These assertions read the workflow as data (Bun.YAML), so they pin properties, not step text.
 *
 * History: docs/dev/changesets/2026-12-25-bazel-rust-3-bazel-ci-cache.md (#bazel-rust-3 12/12)
 */

type Step = { name?: string; id?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown>; env?: Record<string, string> };
type Job = {
  name?: string;
  if?: string;
  needs?: string | string[];
  permissions?: Record<string, string>;
  outputs?: Record<string, string>;
  steps?: Step[];
};
type Workflow = { on: Record<string, unknown>; permissions?: Record<string, string>; jobs: Record<string, Job> };

const ROOT = join(import.meta.dir, "..");
const bazel = () => Bun.YAML.parse(readFileSync(join(ROOT, ".github", "workflows", "bazel.yml"), "utf8")) as Workflow;

const MASTER_PUSH = ["github.event_name == 'push'", "github.ref == 'refs/heads/master'"];

const jobNamed = (name: string): [string, Job] => {
  const found = Object.entries(bazel().jobs).filter(([, job]) => job.name === name);
  expect(found).toHaveLength(1);
  return found[0];
};
const steps = (job: Job) => job.steps ?? [];
const indexOf = (job: Job, match: (step: Step) => boolean) => steps(job).findIndex(match);
const usesAction = (prefix: string) => (step: Step) => (step.uses ?? "").startsWith(prefix);
const runs = (pattern: RegExp) => (step: Step) => pattern.test(step.run ?? "");

describe("the Bazel cache", () => {
  test("master pushes run the check, which selects every target outside a pull request", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.on.push).toEqual({ branches: ["master"] });
  });

  test("every run restores the newest entry of its os/arch, which holds the repository cache alone", () => {
    // Given
    const [, job] = jobNamed("Bazel");

    // When
    const restore = steps(job).find(usesAction("actions/cache/restore"));

    // Then
    expect(restore).toBeDefined();
    // no disk cache: CI runs with `common:ci --disk_cache=`, so one would be empty
    expect(restore?.with?.path).toBe("~/.cache/bazel-repository-cache");
    expect(String(restore?.with?.key)).toStartWith("bazel-v1-");
    const prefixes = String(restore?.with?.["restore-keys"]).trim().split("\n").map((line) => line.trim());
    expect(prefixes).toHaveLength(2);
    for (const prefix of prefixes) expect(prefix).toStartWith("bazel-v1-");
    expect(restore?.if).toBeUndefined();
  });

  test("the key names the os, the arch, the runner image and the Bazel inputs, which pin the toolchain", () => {
    // Given
    const [, job] = jobNamed("Bazel");
    const keyStep = steps(job).find((step) => step.id === "key");

    // When
    const key = String(steps(job).find(usesAction("actions/cache/restore"))?.with?.key);

    // Then
    expect(key).toContain("runner.os");
    expect(key).toContain("runner.arch");
    expect(key).toContain("steps.key.outputs.image");
    expect(keyStep?.run ?? "").toContain("ImageOS");
    // the C/C++ toolchain is Bazel's, pinned in MODULE.bazel: no host compiler names the key
    expect(keyStep?.run ?? "").not.toMatch(/clang/);
    for (const input of ["MODULE.bazel", ".bazelversion", ".bazelrc", "Cargo.lock"]) expect(key).toContain(input);
    expect(key).toContain("github.run_id");
  });

  test("only a master push saves, after trimming to the working set and checking the ceiling", () => {
    // Given
    const [, job] = jobNamed("Bazel");

    // When
    const marker = indexOf(job, runs(/bazel-cache-marker/));
    const acceptance = indexOf(job, runs(/scripts\/bazel-acceptance\.sh/));
    const prune = indexOf(job, runs(/bun scripts\/bazel-cache\.ts prune/));
    const save = indexOf(job, usesAction("actions/cache/save"));

    // Then
    expect(marker).toBeGreaterThanOrEqual(0);
    expect(marker).toBeLessThan(acceptance);
    expect(prune).toBeGreaterThan(acceptance);
    expect(save).toBeGreaterThan(prune);
    for (const index of [prune, save]) for (const clause of MASTER_PUSH) expect(steps(job)[index].if ?? "").toContain(clause);
    expect(steps(job)[save].if ?? "").toContain("steps.prune.outputs.save == 'true'");
    expect(steps(job)[prune].id).toBe("prune");
    expect(steps(job)[prune].run).toContain("--max-gb");
    expect(steps(job)[prune].run).toContain("prune ~/.cache/bazel-repository-cache");
    expect(steps(job)[prune].run).not.toContain("--also");
  });

  test("the save writes the key the restore looked for", () => {
    // Given
    const [, job] = jobNamed("Bazel");

    // When
    const restore = steps(job).find(usesAction("actions/cache/restore"));
    const save = steps(job).find(usesAction("actions/cache/save"));

    // Then
    expect(save?.with?.key).toBe(restore?.with?.key);
    expect(save?.with?.path).toBe(restore?.with?.path);
  });

  test("the Bazel job holds no write permission: the workflow stays read-only", () => {
    // When
    const wf = bazel();
    const [, job] = jobNamed("Bazel");

    // Then
    expect(wf.permissions).toEqual({ contents: "read", "pull-requests": "read" });
    expect(job.permissions).toBeUndefined();
  });

  test("a separate retention job alone holds actions: write, after a master save, and keeps one entry", () => {
    // Given
    const [bazelId] = jobNamed("Bazel");

    // When
    const [, retention] = jobNamed("Bazel cache retention");

    // Then
    expect(retention.permissions).toEqual({ actions: "write", contents: "read" });
    expect(([] as string[]).concat(retention.needs ?? [])).toContain(bazelId);
    for (const clause of MASTER_PUSH) expect(retention.if ?? "").toContain(clause);
    expect(retention.if ?? "").toContain(`needs.${bazelId}.outputs.saved == 'true'`);
    expect(steps(retention).some(runs(/bun scripts\/bazel-cache\.ts retention --prefix /))).toBe(true);
  });

  test("the Bazel job tells the retention job whether it saved, and under which prefix", () => {
    // When
    const [, job] = jobNamed("Bazel");

    // Then
    expect(Object.keys(job.outputs ?? {})).toEqual(expect.arrayContaining(["saved", "prefix"]));
  });
  test("the log shows the disk headroom before and after the build, even when the build fails", () => {
    // Given
    const [, job] = jobNamed("Bazel");
    const acceptance = indexOf(job, runs(/scripts\/bazel-acceptance\.sh/));

    // When
    const after = indexOf(job, (step) => (step.run ?? "").trim() === "df -h /" && (step.if ?? "").includes("!cancelled()"));

    // Then: two runs with a disk cache died with No space left on device
    expect(steps(job)[acceptance].run ?? "").toMatch(/^df -h \/\n/);
    expect(after).toBe(acceptance + 1);
  });

  test("a master push is never cancelled by the next one, so a busy master still saves", () => {
    // When
    const { concurrency } = bazel() as Workflow & { concurrency?: { "cancel-in-progress": unknown } };

    // Then
    expect(concurrency?.["cancel-in-progress"]).toBe("${{ github.event_name != 'push' }}");
  });
});


describe("around the cache", () => {
  test("the ci config turns the repo contents cache off, so the entry holds downloads, not extractions", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then
    expect(bazelrc).toMatch(/^common:ci --repo_contents_cache=$/m);
  });

  test("CI's script tests run both cache tests", () => {
    // When
    const ci = Bun.YAML.parse(readFileSync(join(ROOT, ".github", "workflows", "ci.yml"), "utf8")) as Workflow;
    const scriptTests = steps(ci.jobs["generated-code"]).find((step) => step.name === "CI script tests");

    // Then
    expect(scriptTests?.run).toContain("./scripts/bazel-cache.test.ts");
    expect(scriptTests?.run).toContain("./scripts/bazel-cache-ci.test.ts");
  });
});
