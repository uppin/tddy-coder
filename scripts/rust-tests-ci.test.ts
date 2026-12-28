import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

/**
 * Bazel is what the required Rust checks run. The `master` ruleset requires `Rust tests`, `Rust lint`
 * and `Rust build` by name, whichever workflow they come from: they are the results of the job that builds,
 * tests and lints the changed Rust code, in bazel.yml, and no workflow runs cargo.
 *
 * It requires `Generated code` too, which is the result of a job in ci.yml.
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

/** The name GitHub gives the job's check when the jobs it needs ended with these results. */
const checkNameOf = (job: Job, results: string[] = ["success"]): string | undefined => {
  const expression = job.name?.match(/^\$\{\{ (.*) \}\}$/)?.[1];
  if (expression === undefined) return job.name;
  const evaluate = new Function("contains", "results", `return ${expression.replaceAll("needs.*.result", "results")};`);
  return evaluate((list: string[], item: string) => list.includes(item), results);
};

/** Every job with this check name, as `file:key`, with the job. */
const jobsNamed = (name: string): [string, Job][] =>
  files().flatMap((file) =>
    Object.entries(workflow(file).jobs)
      .filter(([, job]) => (job.name?.includes("needs.*.result") ? checkNameOf(job) : job.name) === name)
      .map(([key, job]): [string, Job] => [`${file}:${key}`, job]),
  );
const theOnlyJobNamed = (name: string): [string, Job] => {
  const found = jobsNamed(name);
  expect(found.map(([id]) => id)).toHaveLength(1);
  return found[0];
};

describe("the required Rust checks run on Bazel", () => {
  test.each([
    ["Rust build", "bazel-changed", ["gate", "bazel-changed"]],
    ["Rust tests", "bazel-changed-tests", ["gate", "bazel-changed", "bazel-changed-tests"]],
    ["Rust lint", "bazel-changed-lint", ["gate", "bazel-changed", "bazel-changed-lint"]],
  ])("%s is one job, which takes its result from `%s` and waits for no other part", (name, part, needs) => {
    // When: a second job of the name, even one that is off, would pass for the check while the real one still runs
    const [id, check] = theOnlyJobNamed(name);

    // Then
    expect(id).toStartWith("bazel.yml:");
    expect(needsOf(check)).toEqual(needs);
    expect(check.if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(check.env).toEqual({ OUTCOME: `\${{ needs.${part}.result }}` });
  });

  /** What the step of a required check does with what the other jobs reported. */
  const checkWith = (env: { BUILD: string; SCOPE: string; OUTCOME: string }) => {
    const [step] = stepsOf(theOnlyJobNamed("Rust tests")[1]);
    return spawnSync("bash", ["-e", "-c", step.run ?? ""], { env: { PATH: process.env.PATH, ...env } }).status;
  };

  test.each([
    ["the part succeeded", { BUILD: "success", SCOPE: "changed", OUTCOME: "success" }],
    ["no Rust code changed", { BUILD: "success", SCOPE: "none", OUTCOME: "skipped" }],
  ])("a required check passes when %s", (_, env) => {
    expect(checkWith(env)).toBe(0);
  });

  test.each([
    ["the part failed", { BUILD: "success", SCOPE: "changed", OUTCOME: "failure" }],
    ["the build failed, so the part never ran", { BUILD: "failure", SCOPE: "changed", OUTCOME: "skipped" }],
    ["the build was cancelled", { BUILD: "cancelled", SCOPE: "none", OUTCOME: "skipped" }],
    ["the gate failed", { BUILD: "skipped", SCOPE: "", OUTCOME: "skipped" }],
  ])("a required check fails when %s", (_, env) => {
    expect(checkWith(env)).toBe(1);
  });

  const REQUIRED = ["Rust build", "Rust tests", "Rust lint"];
  type Run = Record<"gate" | "bazel-changed" | "bazel-changed-tests" | "bazel-changed-lint", string>;
  const PASSED: Run = { gate: "success", "bazel-changed": "success", "bazel-changed-tests": "success", "bazel-changed-lint": "success" };
  const CANCELLED_AT_ONCE: Run = { gate: "cancelled", "bazel-changed": "cancelled", "bazel-changed-tests": "cancelled", "bazel-changed-lint": "cancelled" };
  const CANCELLED_WHILE_COMPILING: Run = { ...CANCELLED_AT_ONCE, gate: "success" };
  const CANCELLED_WHILE_TESTING: Run = { ...PASSED, "bazel-changed-tests": "cancelled", "bazel-changed-lint": "cancelled" };

  /** The checks the three jobs of a run leave on the commit: name and conclusion. */
  const checksOf = (run: Run): [string | undefined, string][] =>
    REQUIRED.map((name) => {
      const [, job] = theOnlyJobNamed(name);
      const part = job.env?.OUTCOME.match(/needs\.([\w-]+)\.result/)?.[1] as keyof Run;
      const cut = run.gate !== "success";
      const failed = checkWith({ MODE: cut ? "" : "full", BUILD: run["bazel-changed"], SCOPE: cut ? "" : "changed", OUTCOME: run[part] });
      return [checkNameOf(job, needsOf(job).map((need) => run[need as keyof Run])), failed ? "failure" : "success"];
    });

  /** What a merge reads for each required check of a commit: of its runs, oldest first, the newest that has the check. */
  const requiredChecks = (...runs: Run[]) =>
    REQUIRED.map((name) => runs.flatMap(checksOf).findLast(([check]) => check === name)?.[1] ?? "missing");

  test.each([
    ["before its gate answered", CANCELLED_AT_ONCE],
    ["while it compiled", CANCELLED_WHILE_COMPILING],
  ])("a run cancelled %s leaves the required checks to the other run of the commit, whichever is newer", (_, cancelled) => {
    // Given: a push and a `ready_for_review` at the same moment start two runs, and one cancels the other

    // Then
    expect(requiredChecks(cancelled, PASSED)).toEqual(["success", "success", "success"]);
    expect(requiredChecks(PASSED, cancelled)).toEqual(["success", "success", "success"]);
  });

  test("a commit whose only run was cancelled is not green: the checks the run did not finish are missing", () => {
    expect(requiredChecks(CANCELLED_AT_ONCE)).toEqual(["missing", "missing", "missing"]);
    expect(requiredChecks(CANCELLED_WHILE_COMPILING)).toEqual(["missing", "missing", "missing"]);
    expect(requiredChecks(CANCELLED_WHILE_TESTING)).toEqual(["success", "missing", "missing"]);
  });

  test("a cancelled run hides no failure of the other run", () => {
    // Given
    const failed: Run = { ...PASSED, "bazel-changed-tests": "failure" };

    // Then
    expect(requiredChecks(failed, CANCELLED_AT_ONCE)).toEqual(["success", "failure", "success"]);
    expect(requiredChecks(CANCELLED_AT_ONCE, failed)).toEqual(["success", "failure", "success"]);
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

describe("the required check `Generated code`", () => {
  const NAME = "Generated code";
  const theCheck = () => theOnlyJobNamed(NAME)[1];
  const resultWith = (outcome: string) => spawnSync("bash", ["-e", "-c", stepsOf(theCheck())[0].run ?? ""], { env: { PATH: process.env.PATH, OUTCOME: outcome } }).status;

  test("it is one job, which takes its result from the job that does the work, and no other job has its name", () => {
    // When: under the required name, the skipped job of a draft would pass for the check
    const [id, check] = theOnlyJobNamed(NAME);

    // Then
    expect(id).toBe("ci.yml:generated-code-check");
    expect(needsOf(check)).toEqual(["gate", "generated-code"]);
    expect(check.if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(stepsOf(check)).toHaveLength(1);
    expect(check.env).toEqual({ OUTCOME: "${{ needs.generated-code.result }}" });
    expect(commandsOf(workflow("ci.yml").jobs["generated-code"])).toContain("scripts/generated-code.sh check");
  });

  test.each([
    ["success", 0],
    ["failure", 1],
    ["skipped", 1],
    ["", 1],
  ])("a job that ended '%s' makes it exit %d", (outcome, status) => {
    expect(resultWith(outcome)).toBe(status);
  });

  test.each([
    ["before its gate answered", ["cancelled", "cancelled"]],
    ["while the job ran", ["success", "cancelled"]],
  ])("a run cancelled %s leaves the required check to the other run of the commit", (_, results) => {
    expect(checkNameOf(theCheck(), results)).toBe("Generated code (cancelled run)");
  });
});
