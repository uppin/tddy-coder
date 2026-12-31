import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * The web packages under Bazel, and `Web tests`, the workflow that builds and tests them. It is a
 * cluster of its own: it shares no job, cache key or queue with the Rust checks.
 *
 * These assertions read the files as data, so they pin properties, not step text.
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
type Job = { name?: string; needs?: string[]; "runs-on"?: string; steps?: Step[]; strategy?: { "max-parallel"?: number; matrix?: Record<string, unknown[]> } };
type Workflow = { concurrency?: { group: string }; jobs: Record<string, Job> };

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => readFileSync(join(ROOT, path), "utf8");
const workflow = (file: string) => Bun.YAML.parse(text(`.github/workflows/${file}`)) as Workflow;

const web = () => workflow("bazel-web.yml");
const rust = () => workflow("bazel.yml");
const jobs = (of: Workflow) => Object.values(of.jobs);
const steps = (of: Workflow) => jobs(of).flatMap((job) => job.steps ?? []);
const cacheKeys = (of: Workflow) =>
  steps(of)
    .filter((step) => step.uses?.startsWith("actions/cache"))
    .map((step) => String(step.with?.key));
/** What a cache key starts with, before the first expression. */
const family = (key: string) => key.split("${{")[0];

/** Jobs this workflow may hold at once, of the 20 GitHub gives the whole account. */
const WEB_JOB_CAP = 10;

describe("npm packages under Bazel", () => {
  test("the rules never report usage to their vendor", () => {
    expect(text(".bazelrc").split("\n")).toContain("common --repo_env=DO_NOT_TRACK=1");
  });

  test("no package may run a script when it is installed", () => {
    const settings = Bun.YAML.parse(text("pnpm-workspace.yaml")) as { onlyBuiltDependencies?: string[] };

    expect(settings.onlyBuiltDependencies).toEqual([]);
  });

  test("every package with an install script says how it is covered", () => {
    const listed = JSON.parse(text("scripts/web-install-scripts.json")) as Record<string, string>;

    expect(Object.keys(listed).sort()).toEqual(["@bufbuild/buf", "cypress", "edgedriver", "esbuild", "geckodriver", "msw", "tesseract.js"]);
    expect(Object.values(listed).filter((how) => how.trim() === "")).toEqual([]);
  });

  test("the repository names no registry but the public one", () => {
    const named = [".bazelrc", "MODULE.bazel", "pnpm-workspace.yaml"].flatMap((file) => text(file).match(/https?:\/\/[^\s"']*npm[^\s"']*/g) ?? []);

    expect(named.filter((address) => !address.startsWith("https://registry.npmjs.org"))).toEqual([]);
  });
});

describe("Web tests", () => {
  test("is a check of its own", () => {
    expect(jobs(web()).map((job) => job.name)).toContain("Web tests");
    expect(jobs(rust()).map((job) => job.name)).not.toContain("Web tests");
  });

  test("shares no cache with the Rust checks", () => {
    const rustFamilies = cacheKeys(rust()).map(family);

    expect(cacheKeys(web())).not.toEqual([]);
    expect(cacheKeys(web()).map(family).filter((key) => rustFamilies.includes(key))).toEqual([]);
  });

  test("reports the browser test shards as one fixed-name check", () => {
    const summary = web().jobs["web-component-tests"];

    expect(summary.name).toContain("'Web component tests'");
    expect(summary.needs).toEqual(expect.arrayContaining(["gate", "component-tests-plan", "web-test-shard"]));
  });

  test("waits in no queue of the Rust checks", () => {
    expect(web().concurrency?.group).toStartWith("web-");
    expect(rust().concurrency?.group).not.toStartWith("web-");
  });

  test("never holds more than its share of the account's jobs", () => {
    // The gate runs first and alone, the summary and then the cleanup run alone once every shard has
    // finished (the cleanup needs the summary), so only the jobs between them can overlap.
    const head = ["gate"];
    const tail = ["web-component-tests", "drop-superseded"];
    const legsOf = (job: Job) => {
      const legs = Object.values(job.strategy?.matrix ?? {}).reduce(
        (product, values) => product * (Array.isArray(values) ? values.length : 1),
        1,
      );
      return Math.min(legs, job.strategy?.["max-parallel"] ?? legs);
    };
    const middle = Object.entries(web().jobs).filter(([id]) => ![...head, ...tail].includes(id));
    const most = Math.max(1, middle.reduce((sum, [, job]) => sum + legsOf(job), 0));

    expect(web().jobs["drop-superseded"].needs).toContain("web-component-tests");
    expect(most).toBeLessThanOrEqual(WEB_JOB_CAP);
  });

  test("starts from master's results and keeps its own, also after a failure", () => {
    const restore = steps(web()).find((step) => step.uses?.startsWith("actions/cache/restore"));
    const save = steps(web()).find((step) => step.uses?.startsWith("actions/cache/save"));

    expect(String(restore?.with?.["restore-keys"])).toContain("master");
    expect(save?.if).toContain("!cancelled()");
  });

  test("saves only what master's entry does not hold, on master all of it", () => {
    // Given: an entry of master, and what a run then finds in its own and adds
    const home = mkdtempSync(join(tmpdir(), "web-cache-"));
    const disk = join(home, ".cache/bazel-disk-cache/cas");
    const run = (pattern: RegExp) => spawnSync("bash", ["-e", "-c", steps(web()).find((step) => pattern.test(step.run ?? ""))?.run ?? "exit 99"], { env: { PATH: process.env.PATH, HOME: home, RUNNER_TEMP: home } }).status;
    mkdirSync(disk, { recursive: true });
    writeFileSync(join(disk, "of master"), "");

    // When
    const noted = run(/find .*of-master/);
    writeFileSync(join(disk, "own"), "");
    const left = run(/rm .*of-master|of-master.*rm/s);

    // Then
    expect([noted, left]).toEqual([0, 0]);
    expect(readdirSync(disk)).toEqual(["own"]);
    const all = steps(web());
    const order = [/find .*of-master/, /bazel-run\.sh test --keep_going/, /rm .*of-master|of-master.*rm/s].map((pattern) => all.findIndex((step) => pattern.test(step.run ?? "")));
    expect(order).toEqual(order.toSorted((a, b) => a - b));
    expect(all.findIndex((step) => step.uses?.startsWith("actions/cache/save"))).toBeGreaterThan(order[2]);
    for (const index of [order[0], order[2]]) expect(all[index].if).toContain("steps.cache.outputs.own != steps.cache.outputs.master");
  });

  test("runs the web targets, and the Rust checks leave them out", () => {
    const run = steps(web()).map((step) => step.run ?? "").join("\n");

    expect(run).toContain("--test_tag_filters=web");
    expect(text("scripts/bazel-changed.ts")).toContain("--test_tag_filters=-external,-web");
    expect(text("scripts/bazel-test.sh")).toContain("--test_tag_filters=-nonhermetic,-web");
  });
});
