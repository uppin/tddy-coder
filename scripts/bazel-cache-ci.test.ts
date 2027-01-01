import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/**
 * The Bazel CI cache in the workflow: Bazel's repository cache (downloads); CI keeps no disk cache.
 * On a `master` push one job fetches what every target needs and is the only one that saves; every job
 * that runs Bazel restores the newest entry of its os/arch; the save is trimmed and capped first; and a
 * separate job — the only one holding `actions: write` — deletes the previous entries after a save.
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

/** The jobs that run Bazel on the tree, by key; `bazel-cache` is the one that saves. */
const BAZEL_JOBS = ["bazel-changed", "bazel-changed-tests", "bazel-changed-lint", "bazel-cache"];
const job = (key: string): Job => {
  const found = bazel().jobs[key];
  expect(found).toBeDefined();
  return found;
};
const cacheJob = () => job("bazel-cache");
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
  test("master pushes run the workflow", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.on.push).toEqual({ branches: ["master"] });
  });

  test.each(BAZEL_JOBS)("%s restores the newest entry of its os/arch, which holds the repository cache alone", (key) => {
    // Given
    const of = job(key);

    // When
    const restore = steps(of).find(usesAction("actions/cache/restore"));

    // Then
    expect(restore).toBeDefined();
    // no disk cache: CI runs with `common:ci --disk_cache=`, so one would be empty
    expect(restore?.with?.path).toBe("~/.cache/bazel-repository-cache");
    expect(String(restore?.with?.key)).toStartWith("bazel-v1-");
    const prefixes = String(restore?.with?.["restore-keys"]).trim().split("\n").map((line) => line.trim());
    expect(prefixes).toHaveLength(2);
    for (const prefix of prefixes) expect(prefix).toStartWith("bazel-v1-");
    expect(restore?.if).toBeUndefined();
    expect(restore?.with).toEqual(steps(cacheJob()).find(usesAction("actions/cache/restore"))?.with);
  });

  test("the key names the os, the arch, the runner image and the Bazel inputs, which pin the toolchain", () => {
    // Given
    const keyStep = steps(cacheJob()).find((step) => step.id === "key");

    // When
    const key = String(steps(cacheJob()).find(usesAction("actions/cache/restore"))?.with?.key);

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
    const of = cacheJob();

    // When
    const marker = indexOf(of, runs(/bazel-cache-marker/));
    const fetch = indexOf(of, runs(/scripts\/bazel-run\.sh build --nobuild /));
    const prune = indexOf(of, runs(/bun scripts\/bazel-cache\.ts prune/));
    const save = indexOf(of, usesAction("actions/cache/save"));

    // Then
    expect(marker).toBeGreaterThanOrEqual(0);
    expect(marker).toBeLessThan(fetch);
    expect(prune).toBeGreaterThan(fetch);
    expect(save).toBeGreaterThan(prune);
    for (const index of [prune, save]) for (const clause of MASTER_PUSH) expect(steps(of)[index].if ?? "").toContain(clause);
    for (const clause of MASTER_PUSH) expect(of.if ?? "").toContain(clause);
    expect(steps(of)[save].if ?? "").toContain("steps.prune.outputs.save == 'true'");
    expect(steps(of)[prune].id).toBe("prune");
    expect(steps(of)[prune].run).toContain("--max-gb");
    expect(steps(of)[prune].run).toContain("prune ~/.cache/bazel-repository-cache");
    expect(steps(of)[prune].run).not.toContain("--also");
  });

  test("the marker lists the downloads that were restored, under the path the trim is given, so an unchanged set is not saved again", () => {
    // Given
    const home = mkdtempSync(join(tmpdir(), "bazel-cache-marker-"));
    const restored = join(home, ".cache/bazel-repository-cache/content_addressable/sha256/aa/file");
    mkdirSync(dirname(restored), { recursive: true });
    writeFileSync(restored, "x");
    const outputs = join(home, "outputs");
    const env = { ...process.env, HOME: home, RUNNER_TEMP: home, BAZEL_CACHE_MAX_GB: "4", GITHUB_OUTPUT: outputs };
    const runStep = (pattern: RegExp) => spawnSync("bash", ["-euo", "pipefail", "-c", steps(cacheJob()).find(runs(pattern))?.run ?? "exit 9"], { cwd: ROOT, env, encoding: "utf8" });

    // When: the fetch in between uses the one download there is
    const marked = runStep(/bazel-cache-marker"$/m);
    const later = new Date(Date.now() + 5_000);
    utimesSync(restored, later, later);
    const trimmed = runStep(/bazel-cache\.ts prune/);

    // Then
    expect([marked.status, trimmed.status, trimmed.stderr]).toEqual([0, 0, expect.stringContaining("nothing new")]);
    expect(readFileSync(outputs, "utf8")).toContain("save=false");
    rmSync(home, { recursive: true, force: true });
  });

  test("the saving job fetches what every target needs, so the trim keeps what each building job reads", () => {
    // When
    const fetch = steps(cacheJob()).find(runs(/--nobuild/));

    // Then: a job that builds reads only what its targets need, and a cache trimmed to that would drop the rest
    expect(fetch?.run).toContain("//...");
    expect(fetch?.run).toContain("--keep_going");
  });

  test("the saving job leaves out the npm packages, which only the web packages use", () => {
    // When
    const fetch = steps(cacheJob()).find(runs(/--nobuild/))?.run ?? "";

    // Then: the targets that link them are in the root package, and carry no tag
    expect(fetch).toContain("--build_tag_filters=-web");
    expect(fetch.split(/\s+/)).toContain("-//:all");
  });

  test("a failed fetch saves nothing, so the previous entry stays", () => {
    // When
    const after = steps(cacheJob()).filter(
      (step) => runs(/bazel-cache\.ts prune/)(step) || usesAction("actions/cache/save")(step),
    );

    // Then: with no status function in its condition, a step runs only if the ones before it succeeded
    expect(after).toHaveLength(2);
    for (const step of after) expect(step.if).not.toMatch(/always\(\)|cancelled\(\)|failure\(\)/);
  });

  test("the save writes the key the restore looked for", () => {
    // Given
    const of = cacheJob();

    // When
    const restore = steps(of).find(usesAction("actions/cache/restore"));
    const save = steps(of).find(usesAction("actions/cache/save"));

    // Then
    expect(save?.with?.key).toBe(restore?.with?.key);
    expect(save?.with?.path).toBe(restore?.with?.path);
  });

  test("no job that runs the tree's build may write the cache", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.permissions).toEqual({ contents: "read", "pull-requests": "read" });
    for (const key of BAZEL_JOBS) expect(job(key).permissions?.actions).not.toBe("write");
  });

  test("a separate retention job holds actions: write, after a master save, and keeps one entry", () => {
    // Given
    const [cacheId] = jobNamed("Bazel cache");

    // When
    const [, retention] = jobNamed("Bazel cache retention");

    // Then
    expect(retention.permissions).toEqual({ actions: "write", contents: "read" });
    expect(([] as string[]).concat(retention.needs ?? [])).toContain(cacheId);
    for (const clause of MASTER_PUSH) expect(retention.if ?? "").toContain(clause);
    expect(retention.if ?? "").toContain(`needs.${cacheId}.outputs.saved == 'true'`);
    expect(steps(retention).some(runs(/bun scripts\/bazel-cache\.ts retention --prefix /))).toBe(true);
  });

  test("the saving job tells the retention job whether it saved, and under which prefix", () => {
    // When
    const of = cacheJob();

    // Then
    expect(Object.keys(of.outputs ?? {})).toEqual(expect.arrayContaining(["saved", "prefix"]));
  });
  test("a master push is never cancelled while it compiles, so a busy master still saves", () => {
    // When
    const run = bazel() as unknown as { concurrency: { "cancel-in-progress": unknown } };
    const compile = bazel().jobs["bazel-changed"] as { concurrency?: unknown };

    // Then: a push cancels no run, and the job has no rule of its own
    expect(run.concurrency["cancel-in-progress"]).toBe("${{ github.event_name != 'push' }}");
    expect(compile.concurrency).toBeUndefined();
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
