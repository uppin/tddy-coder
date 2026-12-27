import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

/**
 * Bazel is what the required Rust checks run. The `master` ruleset requires `Rust tests`, `Rust lint`
 * and `Rust build` by name, whichever workflow they come from: they are the results of the job that builds,
 * tests and lints the changed Rust code, in bazel.yml, and no workflow runs cargo.
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
type Job = { name?: string; if?: string; needs?: string | string[]; env?: Record<string, string>; outputs?: Record<string, string>; steps?: Step[] };
type Workflow = { on: Record<string, unknown>; permissions?: Record<string, string>; jobs: Record<string, Job> };

const ROOT = join(import.meta.dir, "..");
const WORKFLOWS = join(ROOT, ".github", "workflows");
const files = () => readdirSync(WORKFLOWS).filter((file) => file.endsWith(".yml"));
const text = (file: string) => readFileSync(join(WORKFLOWS, file), "utf8");
const workflow = (file: string) => Bun.YAML.parse(text(file)) as Workflow;
const stepsOf = (job: Job) => job.steps ?? [];
const commandsOf = (job: Job) => stepsOf(job).map((step) => step.run ?? "").join("\n");
const needsOf = (job: Job) => [job.needs ?? []].flat();

/** Every job with this check name, as `file:key`, with the job. */
const jobsNamed = (name: string): [string, Job][] =>
  files().flatMap((file) =>
    Object.entries(workflow(file).jobs)
      .filter(([, job]) => job.name === name)
      .map(([key, job]): [string, Job] => [`${file}:${key}`, job]),
  );
const theOnlyJobNamed = (name: string): [string, Job] => {
  const found = jobsNamed(name);
  expect(found.map(([id]) => id)).toHaveLength(1);
  return found[0];
};

describe("the required Rust checks run on Bazel", () => {
  test.each([
    ["Rust build", "build"],
    ["Rust tests", "tests"],
    ["Rust lint", "lint"],
  ])("%s is one job, which takes its result from the changed Rust code's `%s`", (name, output) => {
    // When: a second job of the name, even one that is off, would pass for the check while the real one still runs
    const [id, check] = theOnlyJobNamed(name);

    // Then
    expect(id).toStartWith("bazel.yml:");
    expect(needsOf(check)).toEqual(["gate", "bazel-changed"]);
    expect(check.if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(check.env).toEqual({ OUTCOME: `\${{ needs.bazel-changed.outputs.${output} }}` });
    expect(workflow("bazel.yml").jobs["bazel-changed"].outputs).toHaveProperty(output);
  });

  /** What the step of a required check does with what the other jobs reported. */
  const checkWith = (env: { MODE: string; JOB: string; SCOPE: string; OUTCOME: string }) => {
    const [step] = stepsOf(theOnlyJobNamed("Rust tests")[1]);
    return spawnSync("bash", ["-e", "-c", step.run ?? ""], { env: { PATH: process.env.PATH, ...env } }).status;
  };

  test.each([
    ["the part succeeded", { MODE: "full", JOB: "success", SCOPE: "changed", OUTCOME: "success" }],
    ["the part succeeded and another failed", { MODE: "full", JOB: "failure", SCOPE: "changed", OUTCOME: "success" }],
    ["no Rust code changed", { MODE: "full", JOB: "success", SCOPE: "none", OUTCOME: "" }],
    ["the change is documentation only", { MODE: "docs-only", JOB: "skipped", SCOPE: "", OUTCOME: "" }],
  ])("a required check passes when %s", (_, env) => {
    expect(checkWith(env)).toBe(0);
  });

  test.each([
    ["the part failed", { MODE: "full", JOB: "failure", SCOPE: "changed", OUTCOME: "failure" }],
    ["the build failed, so the part never ran", { MODE: "full", JOB: "failure", SCOPE: "changed", OUTCOME: "" }],
    ["the job was cancelled", { MODE: "full", JOB: "cancelled", SCOPE: "none", OUTCOME: "" }],
    ["the gate failed", { MODE: "", JOB: "skipped", SCOPE: "", OUTCOME: "" }],
  ])("a required check fails when %s", (_, env) => {
    expect(checkWith(env)).toBe(1);
  });

  test("they run on every pull request event the other required checks run on", () => {
    // When
    const { on } = workflow("bazel.yml");

    // Then
    expect(on.pull_request).toEqual(workflow("ci.yml").on.pull_request);
    expect(on.push).toEqual({ branches: ["master"] });
    expect(Object.keys(on)).toContain("workflow_dispatch");
  });

  test("a pull request builds what it affects, and master and a dispatch build everything", () => {
    // When
    const select = stepsOf(workflow("bazel.yml").jobs["bazel-select"]).find((step) => step.run?.includes("bazel-affected.ts"));

    // Then
    expect(select?.run).toMatch(/if \[ "\$EVENT" = pull_request \]; then\s+bun scripts\/bazel-affected\.ts --master origin\/master --head "\$HEAD"/);
    expect(select?.run).toMatch(/else\s+bun scripts\/bazel-affected\.ts --all/);
  });

  test("a red Rust test is named by the shard that ran it, with no check run of another name", () => {
    // When
    const publishers = files().flatMap((file) =>
      Object.values(workflow(file).jobs)
        .flatMap(stepsOf)
        .filter((step) => step.uses?.startsWith("mikepenz/action-junit-report"))
        .map((step) => step.with?.check_name),
    );

    // Then
    expect(publishers).not.toContain("Rust tests");
    expect(publishers).not.toContain("Rust e2e tests");
  });

  test("every shard keeps its JUnit report, so a run's test names can be read afterwards", () => {
    // When
    const uploads = stepsOf(workflow("bazel.yml").jobs["bazel-shard"]).filter((step) => step.uses?.startsWith("actions/upload-artifact"));

    // Then
    expect(uploads.map((step) => step.with?.name)).toContain("junit-rust-shard-${{ matrix.shard }}");
  });
});

describe("nothing of the cargo checks is left in CI", () => {
  test.each(["Rust e2e tests", "Rust e2e test archive", "Rust compile timings", "Cache feed (build)", "Cache feed (build arm64)"])(
    "there is no job named %s",
    (name) => {
      expect(jobsNamed(name)).toEqual([]);
    },
  );

  test("no workflow or action runs nextest, or restores a cargo cache or a prebuilt libwebrtc", () => {
    // When
    const leftovers = files().filter((file) => /nextest|Swatinem\/rust-cache|webrtc-prebuilt|CARGO_(PROFILE|INCREMENTAL|TERM)/.test(text(file)));

    // Then
    expect(leftovers).toEqual([]);
    expect(existsSync(join(ROOT, ".github", "actions", "webrtc-prebuilt"))).toBe(false);
  });

  test("nothing uploads binaries that only the cargo tests started", () => {
    // When
    const uploads = files().flatMap((file) => Object.values(workflow(file).jobs).flatMap(stepsOf).map((step) => step.with?.name));

    // Then
    expect(uploads).not.toContain("rust-fixture-bins");
    expect(uploads).not.toContain("nextest-archive");
  });

  test("nextest's configuration and scripts are gone", () => {
    // When
    const left = [...readdirSync(join(ROOT, ".config")), ...readdirSync(join(ROOT, "scripts"))].filter((file) => /nextest|e2e-timing|filterset/.test(file));

    // Then
    expect(left).toEqual([]);
  });
});

describe("around the required Rust checks", () => {
  /** The workflows a comment-driven workflow dispatches, in order. */
  const dispatchedBy = (file: string) =>
    Object.values(workflow(file).jobs)
      .flatMap(stepsOf)
      .flatMap((step) => [...(step.run ?? "").matchAll(/^\s*gh workflow run (\S+)/gm)].map((match) => match[1]));

  test("#forcebuild starts Bazel with the rest, and #forcebazel is gone", () => {
    expect(dispatchedBy("forcebuild.yml")).toEqual(["ci.yml", "bazel.yml", "vm-tests.yml"]);
    expect(files()).not.toContain("forcebazel.yml");
    expect(jobsNamed("Bazel result")).toEqual([]);
  });

  test("no Bazel job writes a commit status: the checks are the pull request's own", () => {
    // When
    const { permissions, jobs } = workflow("bazel.yml");
    const granted = [permissions, ...Object.values(jobs as Record<string, { permissions?: Record<string, string> }>).map((job) => job.permissions)];

    // Then
    expect(granted.flatMap((of) => Object.keys(of ?? {}))).not.toContain("statuses");
  });

  test("the snapshot release waits for Bazel too, and publishes the CI run of the same commit", () => {
    // Given
    const snapshot = workflow("snapshot.yml");
    const trigger = snapshot.on.workflow_run as { workflows: string[] };

    // When
    const resolve = stepsOf(snapshot.jobs.publish).find((step) => step.name === "Resolve the CI run to publish");

    // Then: the run that finished last can be Web's or Bazel's, and the binaries are CI's artifacts
    expect([...trigger.workflows].sort()).toEqual(["Bazel", "CI", "Web"]);
    expect(resolve?.run).toMatch(/gh run list --workflow CI .*--commit "\$sha"/s);
    expect(resolve?.run).not.toContain('run_id="${{ github.event.workflow_run.id }}"');
  });

  test("no acceptance list leaves a test out of Bazel", () => {
    // When
    const lists = join(ROOT, "bazel", "acceptance");
    const excluded = readdirSync(lists).flatMap((file) =>
      readFileSync(join(lists, file), "utf8").split("\n").filter((line) => line.startsWith("excluded ")),
    );

    // Then
    expect(excluded).toEqual([]);
  });
});
