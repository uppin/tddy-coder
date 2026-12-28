import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PLATFORMS } from "./snapshot-release";

/**
 * `Release build`: the binaries that ship, built the way they ship (`-c opt`). On `master` its binaries are the ones
 * the `snapshot` pre-release publishes, so there is one release build per commit.
 *
 * `E2E rig build`: the programs of the e2e tests, which start those binaries, built the same way beside them.
 *
 * `E2E tests`: the e2e tests, run with what those two checks of the same run built. It compiles nothing.
 */

type Step = { id?: string; name?: string; uses?: string; run?: string; if?: string; env?: Record<string, string>; with?: Record<string, unknown> };
type Job = {
  name?: string;
  if?: string;
  needs?: string | string[];
  "runs-on"?: string;
  env?: Record<string, string>;
  outputs?: Record<string, string>;
  strategy?: { "fail-fast"?: boolean; matrix?: Record<string, unknown> };
  steps?: Step[];
};
type Workflow = { name: string; on: Record<string, { types?: string[]; branches?: string[] }>; concurrency: Record<string, string>; permissions: Record<string, string>; jobs: Record<string, Job> };

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");
const FILE = "release-e2e.yml";
const workflow = (file = FILE) => Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow;
const job = (key: string): Job => workflow().jobs[key] ?? {};
const stepsOf = (of: Job) => of.steps ?? [];
const needsOf = (of: Job) => [of.needs ?? []].flat();
const usesOf = (of: Job, action: string) => stepsOf(of).filter((step) => step.uses?.startsWith(action));
const commandsOf = (of: Job) => stepsOf(of).map((step) => step.run ?? "").join("\n");

/** Runs a step's script with `env`, and gives its exit status and what it wrote to $GITHUB_OUTPUT. */
function runStep(step: Step | undefined, env: Record<string, string>) {
  const dir = mkdtempSync(join(tmpdir(), "release-step-"));
  try {
    const output = join(dir, "output");
    writeFileSync(output, "");
    const { status } = spawnSync("bash", ["-e", "-c", step?.run ?? "exit 99"], {
      env: { PATH: "/usr/bin:/bin", GITHUB_OUTPUT: output, RUNNER_TEMP: dir, ...env },
    });
    return { status, output: readFileSync(output, "utf8") };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The command line of the results cache that a step starts. */
function servedBy(step: Step | undefined, env: Record<string, string>) {
  const dir = mkdtempSync(join(tmpdir(), "release-serve-"));
  try {
    spawnSync("bash", ["-c", `nohup() { echo "$@" > served.txt; }; curl() { :; }\n${step?.run}\nwait`], { cwd: dir, env: { PATH: "/usr/bin:/bin", HOME: "/h", RUNNER_TEMP: dir, ...env } });
    return readFileSync(join(dir, "served.txt"), "utf8").trim();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** What a `${{ … }}` expression of the workflow gives for this context. */
function evaluate(expression: string | undefined, context: Record<string, unknown>) {
  const source = (expression ?? "").replace(/^\$\{\{ ?| ?\}\}$/g, "").replaceAll("needs.*.result", "results");
  return new Function("contains", ...Object.keys(context), `return ${source};`)((list: string[], item: string) => list.includes(item), ...Object.values(context));
}

describe("the check `Release build`", () => {
  const check = () => job("release-build");

  test("runs on every ready pull request and every push to master", () => {
    expect(workflow().on.pull_request.types).toEqual(["opened", "synchronize", "reopened", "ready_for_review"]);
    expect(workflow().on.push.branches).toEqual(["master"]);
    expect(Object.keys(workflow().on)).toContain("workflow_dispatch");
  });

  test("takes its result from the job that does the work, and no other job has its name", () => {
    // When: under the check's name, the skipped job of a draft would pass for it once it is required
    const named = readdirSync(WORKFLOWS)
      .filter((file) => file.endsWith(".yml"))
      .flatMap((file) => Object.entries(workflow(file).jobs).map(([key, of]) => [`${file}:${key}`, of.name ?? ""]))
      .filter(([, name]) => name === "Release build" || name.includes("'Release build'"));

    // Then
    expect(named.map(([id]) => id)).toEqual([`${FILE}:release-build`]);
    expect(needsOf(check())).toEqual(["gate", "select", "build"]);
    expect(check().if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(stepsOf(check())).toHaveLength(1);
    expect(check().env).toEqual({
      SELECTED: "${{ needs.select.result }}",
      RELEASE: "${{ needs.select.outputs.release }}",
      OUTCOME: "${{ needs.build.result }}",
    });
  });

  test.each([
    ["the binaries were built", "success", "true", "success", 0],
    ["the change reaches no shipped binary", "success", "false", "skipped", 0],
    ["the build failed", "success", "true", "failure", 1],
    ["the build was skipped although it was needed", "success", "true", "skipped", 1],
    ["the selection failed", "failure", "", "skipped", 1],
    ["the selection gave no answer", "success", "", "skipped", 1],
  ])("%s: exit status as expected", (_, SELECTED, RELEASE, OUTCOME, status) => {
    expect(runStep(stepsOf(check())[0], { SELECTED, RELEASE, OUTCOME }).status).toBe(status);
  });

  test("a cancelled run leaves the check to the other run of the commit", () => {
    expect(evaluate(check().name, { results: ["success", "success", "cancelled"] })).toBe("Release build (cancelled run)");
    expect(evaluate(check().name, { results: ["success", "success", "success"] })).toBe("Release build");
  });
});

describe("what is built, and when", () => {
  const decide = () => stepsOf(job("select")).find((step) => step.id === "scope");

  test("on master always, with nothing to ask Bazel first", () => {
    // `bun` and Bazel are not on this PATH, so the step fails if it asks either
    expect(runStep(decide(), { REF: "refs/heads/master" })).toEqual({ status: 0, output: "release=true\ne2e=true\nweb_rust=true\n" });
    for (const step of stepsOf(job("select")).filter((step) => /bazel-run\.sh/.test(step.run ?? ""))) {
      expect(step.if).toContain("github.ref != 'refs/heads/master'");
    }
  });

  test("on a pull request only when the change reaches a shipped binary", () => {
    expect(decide()?.run).toContain("scripts/release-scope.ts --master origin/master --head");
    expect(job("select").outputs).toEqual({ release: "${{ steps.scope.outputs.release }}", e2e: "${{ steps.scope.outputs.e2e }}", web_rust: "${{ steps.scope.outputs.web_rust }}" });
    expect(job("select").if).toBe("needs.gate.outputs.build == 'true'");
  });

  test.each([
    ["on master, whose runs are release runs", "true", true],
    ["on a pull request that reaches a shipped binary", "true", true],
    ["not when the change reaches no shipped binary", "false", false],
  ])("the build runs %s", (_, release, runs) => {
    const condition = job("build").if;

    expect(needsOf(job("build"))).toEqual(["gate", "select"]);
    expect(evaluate(condition, { needs: { select: { outputs: { release } } } })).toBe(runs);
  });

  test("a release run builds the dashboard bundle beside the binaries, a pull request run none", () => {
    // Given: the step that builds, with BUNDLE deciding the bundle
    const step = stepsOf(job("build")).find((step) => step.id === "build");
    const bundle = (profile: string) =>
      evaluate(step?.env?.BUNDLE, { needs: { gate: { outputs: { profile } } } }) as string;

    // Then
    expect(step?.run).toContain("scripts/bazel-run.sh build -c opt //packages/tddy-web:dist");
    expect(bundle("release")).toBe(true);
    expect(bundle("debug")).toBe(false);
  });

  test("x86_64 on a pull request, and both platforms on master, each on its own kind of runner", () => {
    // Given
    const platforms = job("build").strategy?.matrix?.platform as string;
    const built = (profile: string) => evaluate(platforms, { fromJSON: JSON.parse, needs: { gate: { outputs: { profile } } } });

    // Then
    expect(built("debug")).toEqual([{ triple: "x86_64-unknown-linux-gnu", runner: "ubuntu-24.04" }]);
    expect(built("release")).toEqual([
      { triple: "x86_64-unknown-linux-gnu", runner: "ubuntu-24.04" },
      { triple: "aarch64-unknown-linux-gnu", runner: "ubuntu-24.04-arm" },
    ]);
    expect(job("build")["runs-on"]).toBe("${{ matrix.platform.runner }}");
    expect(job("build").strategy?.["fail-fast"]).toBe(false);
  });

  test.each([
    ["release", ["--set", "release", "--set", "dist", "--set", "desktop", "--bin", "examples/echo_server"], true],
    ["debug", ["--set", "release", "--set", "dist", "--bin", "examples/echo_server"], false],
  ])("with the %s profile everything needed is built by one command, with -c opt, so the desktop app shares the crates", (profile, programs, wantsBundle) => {
    // Given
    const step = stepsOf(job("build")).find((step) => step.id === "build");
    const env = Object.fromEntries(Object.entries(step?.env ?? {}).map(([name, value]) => [name, evaluate(value, { needs: { gate: { outputs: { profile } } } }) as string]));

    // When: stand-ins for the two scripts write what they are asked to build
    const dir = mkdtempSync(join(tmpdir(), "release-build-"));
    try {
      mkdirSync(join(dir, "scripts"));
      writeFileSync(join(dir, "scripts/bazel-bins.sh"), '#!/bin/bash\nprintf "%s\\n" "$@" > bazel-bins.args\n', { mode: 0o755 });
      writeFileSync(join(dir, "scripts/bazel-run.sh"), '#!/bin/bash\nprintf "%s\\n" "$@" > bazel-run.args\n', { mode: 0o755 });
      spawnSync("bash", ["-e", "-c", step?.run ?? "exit 99"], { cwd: dir, env: { PATH: "/usr/bin:/bin", ...env }, encoding: "utf8" });

      // Then: one invocation of each, with what the profile asks for
      const lines = (file: string) => (existsSync(join(dir, file)) ? readFileSync(join(dir, file), "utf8").trim().split("\n") : []);
      expect(lines("bazel-bins.args")).toEqual(["--profile", "release", ...programs, "--out", "target/release"]);
      expect(lines("bazel-run.args")).toEqual(wantsBundle ? ["build", "-c", "opt", "//packages/tddy-web:dist"] : []);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("no other job of the workflow builds a program", () => {
    expect(Object.entries(workflow().jobs).filter(([, of]) => commandsOf(of).includes("bazel-bins.sh")).map(([key]) => key)).toEqual(["build"]);
  });

  test("a new push to a pull request cancels its older run, and a push to master waits for the one before it", () => {
    const { group, "cancel-in-progress": cancel } = workflow().concurrency;

    expect(group).toBe("release-e2e-${{ github.event_name }}-${{ github.head_ref || github.ref_name }}");
    expect(cancel).toBe("${{ github.event_name != 'push' }}");
  });
});

describe("the check `E2E rig build`", () => {
  const check = () => job("e2e-rig-build");

  test("builds the rigs at the same time as the release binaries, neither waiting for the other", () => {
    expect(needsOf(job("rigs"))).toEqual(["gate", "select"]);
    expect(job("rigs").if).toBe("needs.select.outputs.e2e == 'true'");
    expect(needsOf(job("build"))).not.toContain("rigs");
  });

  test("builds them on the platform the e2e tests run on, and no shipped program", () => {
    expect(job("rigs")["runs-on"]).toBe("ubuntu-24.04");
    expect(job("rigs").strategy).toBeUndefined();
    expect(stepsOf(job("rigs")).find((step) => step.id === "build")?.run?.trim()).toBe("scripts/bazel-e2e.sh build");
    expect(commandsOf(job("rigs"))).not.toContain("bazel-bins.sh");
  });

  test("takes its result from the job that does the work, and no other job has its name", () => {
    // When
    const named = readdirSync(WORKFLOWS)
      .filter((file) => file.endsWith(".yml"))
      .flatMap((file) => Object.entries(workflow(file).jobs).map(([key, of]) => [`${file}:${key}`, of.name ?? ""]))
      .filter(([, name]) => name === "E2E rig build" || name.includes("'E2E rig build'"));

    // Then
    expect(named.map(([id]) => id)).toEqual([`${FILE}:e2e-rig-build`]);
    expect(needsOf(check())).toEqual(["gate", "select", "rigs"]);
    expect(check().if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(stepsOf(check())).toHaveLength(1);
    expect(check().env).toEqual({
      SELECTED: "${{ needs.select.result }}",
      E2E: "${{ needs.select.outputs.e2e }}",
      OUTCOME: "${{ needs.rigs.result }}",
    });
  });

  test.each([
    ["the rigs were built", "success", "true", "success", 0],
    ["the change reaches no rig", "success", "false", "skipped", 0],
    ["the build failed", "success", "true", "failure", 1],
    ["the build was skipped although it was needed", "success", "true", "skipped", 1],
    ["the selection failed", "failure", "", "skipped", 1],
    ["the selection gave no answer", "success", "", "skipped", 1],
  ])("%s: exit status as expected", (_, SELECTED, E2E, OUTCOME, status) => {
    expect(runStep(stepsOf(check())[0], { SELECTED, E2E, OUTCOME }).status).toBe(status);
  });

  test("a cancelled run leaves the check to the other run of the commit", () => {
    expect(evaluate(check().name, { results: ["success", "success", "cancelled"] })).toBe("E2E rig build (cancelled run)");
    expect(evaluate(check().name, { results: ["success", "success", "success"] })).toBe("E2E rig build");
  });
});

describe.each([
  ["build", "release"],
  ["rigs", "rigs"],
])("the cache of the job `%s`", (key, family) => {
  const cacheSteps = (action: string) => usesOf(job(key), action).filter((step) => step.with?.path === "~/.cache/bazel-changed");
  const names = (event: Record<string, string>) =>
    Object.fromEntries(
      runStep(stepsOf(job(key)).find((step) => step.id === "entries"), {
        FAMILY: job(key).env?.FAMILY ?? "", RUNNER_OS: "Linux", RUNNER_ARCH: "X64", ImageOS: "ubuntu24", GITHUB_RUN_ID: "7", GITHUB_RUN_ATTEMPT: "1", ON_MASTER: "false", PULL_REQUEST: "", GITHUB_REF_NAME: "", ...event,
      }).output.trim().split("\n").map((line) => line.split("=")),
    );

  test.each([
    ["a push to master", { ON_MASTER: "true" }, "master"],
    ["a pull request", { PULL_REQUEST: "42" }, "pr-42"],
    ["a dispatch on a branch", { GITHUB_REF_NAME: "ci/some-branch" }, "branch-ci-some-branch"],
  ])("%s saves an entry of its own, apart from the entries of the other jobs", (_, event, of) => {
    const id = `bazel-changed-v2-Linux-X64-ubuntu24-${family}`;

    expect(names(event as Record<string, string>)).toEqual({ master: `${id}-master-`, own: `${id}-${of}-`, key: `${id}-${of}-7-1` });
  });

  test("a run starts from master's newest entry and its own, serves both to Bazel, and saves its own", () => {
    // When
    const [master, own] = cacheSteps("actions/cache/restore").map((step) => step.with?.["restore-keys"]);

    // Then
    expect(master).toBe("${{ steps.entries.outputs.master }}");
    expect(own).toBe("${{ steps.entries.outputs.own }}");
    expect(commandsOf(job(key))).toContain("common --remote_download_outputs=all");
    expect(cacheSteps("actions/cache/save").map((step) => step.with?.key)).toEqual(["${{ steps.entries.outputs.key }}"]);
  });

  test.each([
    ["a pull request only reads master's entry, which its own is saved without", "false", "--read"],
    ["master takes over what it uses of the entry before, so that its own is whole", "true", "--from"],
  ])("%s", (_, ON_MASTER, option) => {
    const serving = stepsOf(job(key)).find((step) => step.run?.includes("bazel-results-cache.ts"));

    expect(servedBy(serving, { ON_MASTER })).toBe(`bun scripts/bazel-results-cache.ts --dir /h/.cache/bazel-changed --port 8917 ${option} /h/.cache/bazel-changed-of-master`);
  });

  test("a failed or cancelled pull request run saves too; master saves only a whole build", () => {
    const [save] = cacheSteps("actions/cache/save");
    const saves = (ON_MASTER: string, outcome: string) => evaluate(save.if, { always: () => true, env: { ON_MASTER }, steps: { build: { outcome } } });

    expect(["success", "failure", "cancelled", "skipped"].map((outcome) => saves("false", outcome))).toEqual([true, true, true, false]);
    expect(["success", "failure", "cancelled", "skipped"].map((outcome) => saves("true", outcome))).toEqual([true, false, false, false]);
  });
});

describe("the check `E2E tests`", () => {
  const check = () => job("e2e-tests");
  const tests = () => job("e2e");
  const restores = () => usesOf(tests(), "actions/cache/restore").filter((step) => step.with?.path === "~/.cache/bazel-changed");

  test("waits for both builds of its run, and runs only when both succeeded", () => {
    const starts = (build: string, rigs: string, e2e = "true") =>
      evaluate(tests().if?.replace(/\s+/g, " ").replace("!cancelled()", "true"), { needs: { select: { outputs: { e2e } }, build: { result: build }, rigs: { result: rigs } } });

    expect(needsOf(tests())).toEqual(["select", "build", "rigs"]);
    // Without a status function GitHub adds `success()`, which a skipped web bundle further up makes false.
    expect(tests().if).toContain("!cancelled()");
    expect(starts("success", "success")).toBe(true);
    expect([starts("failure", "success"), starts("success", "failure"), starts("success", "success", "false")]).toEqual([false, false, false]);
  });

  test("starts from exactly the two entries its run saved, whatever attempt saved them", () => {
    // Given
    const saved = restores().filter((step) => step.with?.["fail-on-cache-miss"]);

    // Then: a job that is run again alone keeps the outputs of the jobs before it
    expect(saved.map((step) => step.with?.key)).toEqual(["${{ needs.build.outputs.x64 }}", "${{ needs.rigs.outputs.built }}"]);
    expect(saved.map((step) => step.with?.["restore-keys"])).toEqual([undefined, undefined]);
    expect(job("rigs").outputs?.built).toBe("${{ steps.entries.outputs.key }}");
    expect(job("build").outputs?.x64).toBe("${{ matrix.platform.triple == 'x86_64-unknown-linux-gnu' && steps.entries.outputs.key || '' }}");
  });

  test("and from the entries of master the two builds started from, or the newest ones when those are gone", () => {
    // Given
    const ofMaster = restores().filter((step) => !step.with?.["fail-on-cache-miss"]);

    // Then: on master there are none, because the saved ones are whole
    expect(ofMaster.map((step) => [step.id, step.if, step.with?.key])).toEqual([
      ["release-of-master", "needs.build.outputs.x64-of-master != ''", "${{ needs.build.outputs.x64-of-master }}"],
      ["rigs-of-master", "needs.rigs.outputs.of-master != ''", "${{ needs.rigs.outputs.of-master }}"],
    ]);
    expect(ofMaster.map((step) => step.with?.["restore-keys"])).toEqual(["${{ needs.build.outputs.x64-master }}", "${{ needs.rigs.outputs.master }}"]);
    expect(job("rigs").outputs?.master).toBe("${{ steps.entries.outputs.master }}");
    expect(job("build").outputs?.["x64-master"]).toBe("${{ matrix.platform.triple == 'x86_64-unknown-linux-gnu' && steps.entries.outputs.master || '' }}");
    expect(usesOf(job("rigs"), "actions/cache/restore")[0].id).toBe("of-master");
    expect(job("rigs").outputs?.["of-master"]).toBe("${{ env.ON_MASTER != 'true' && steps.of-master.outputs.cache-matched-key || '' }}");
    expect(job("build").outputs?.["x64-of-master"]).toBe("${{ matrix.platform.triple == 'x86_64-unknown-linux-gnu' && env.ON_MASTER != 'true' && steps.of-master.outputs.cache-matched-key || '' }}");
  });

  test.each([
    ["both are the ones the builds started from", "a-1", "b-1", "test --prebuilt"],
    ["on master, which needs neither", "", "", "test --prebuilt"],
    ["the release build's is gone", "a-2", "b-1", "test"],
    ["the rig build's is gone", "a-1", "", "test"],
  ])("compiles only what an entry that is gone held: %s", (_, release, rigs, command) => {
    // Given
    const running = stepsOf(tests()).find((step) => step.run?.includes("bazel-e2e.sh test"));
    const [builtFrom, rigsFrom] = release === "" ? ["", ""] : ["a-1", "b-1"];
    const context = { needs: { build: { outputs: { "x64-of-master": builtFrom } }, rigs: { outputs: { "of-master": rigsFrom } } }, steps: { "release-of-master": { outputs: { "cache-matched-key": release } }, "rigs-of-master": { outputs: { "cache-matched-key": rigs } } } };
    const whole = evaluate(running?.env?.WHOLE?.replace(/\.([a-z0-9]+(?:-[a-z0-9]+)+)/g, "['$1']"), context);
    const dir = mkdtempSync(join(tmpdir(), "release-e2e-run-"));

    // When
    mkdirSync(join(dir, "scripts"));
    writeFileSync(join(dir, "scripts/bazel-e2e.sh"), 'echo "$@"\n', { mode: 0o755 });
    const { stdout } = spawnSync("bash", ["-e", "-c", (running?.run ?? "").replaceAll("scripts/bazel-e2e.sh", "bash scripts/bazel-e2e.sh")], { cwd: dir, env: { PATH: "/usr/bin:/bin", WHOLE: String(whole) }, encoding: "utf8" });

    // Then
    expect(stdout.trim().split("\n").at(-1)).toBe(command);
  });

  test("runs the tests with what is in them, and fails rather than build anything", () => {
    // When
    const steps = stepsOf(tests());
    const serving = steps.findIndex((step) => step.run?.includes("bazel-results-cache.ts"));
    const running = steps.findIndex((step) => step.run?.includes("scripts/bazel-e2e.sh test --prebuilt"));

    // Then
    expect(tests()["runs-on"]).toBe("ubuntu-24.04");
    expect(servedBy(steps[serving], {})).toBe(
      ["bun scripts/bazel-results-cache.ts --dir /h/.cache/bazel-changed --port 8917", ...["release", "release-of-master", "rigs-of-master"].map((of) => `--read /h/.cache/bazel-changed-of-${of}`)].join(" "),
    );
    expect(running).toBeGreaterThan(serving);
    expect(usesOf(tests(), "actions/cache/save")).toEqual([]);
    expect(usesOf(tests(), "actions/upload-artifact")).toEqual([]);
  });

  test("takes its result from the job that does the work, and no other job has its name", () => {
    // When
    const named = readdirSync(WORKFLOWS)
      .filter((file) => file.endsWith(".yml"))
      .flatMap((file) => Object.entries(workflow(file).jobs).map(([key, of]) => [`${file}:${key}`, of.name ?? ""]))
      .filter(([, name]) => name === "E2E tests" || name.includes("'E2E tests'"));

    // Then
    expect(named.map(([id]) => id)).toEqual([`${FILE}:e2e-tests`]);
    expect(needsOf(check())).toEqual(["gate", "select", "build", "rigs", "e2e"]);
    expect(check().if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(check().env).toEqual({
      SELECTED: "${{ needs.select.result }}",
      E2E: "${{ needs.select.outputs.e2e }}",
      OUTCOME: "${{ needs.e2e.result }}",
    });
  });

  test.each([
    ["the tests passed", "success", "true", "success", 0],
    ["the change reaches no rig", "success", "false", "skipped", 0],
    ["a test failed", "success", "true", "failure", 1],
    ["a build failed, so no test ran", "success", "true", "skipped", 1],
    ["the selection failed", "failure", "", "skipped", 1],
    ["the selection gave no answer", "success", "", "skipped", 1],
  ])("%s: exit status as expected", (_, SELECTED, E2E, OUTCOME, status) => {
    expect(runStep(stepsOf(check())[0], { SELECTED, E2E, OUTCOME }).status).toBe(status);
  });

  test("a cancelled run leaves the check to the other run of the commit", () => {
    expect(evaluate(check().name, { results: ["success", "success", "cancelled"] })).toBe("E2E tests (cancelled run)");
    expect(evaluate(check().name, { results: ["success", "success", "success"] })).toBe("E2E tests");
  });
});

describe("the check `Web tests with Rust programs`", () => {
  const check = () => job("web-rust-tests");
  const tests = () => job("web-rust");
  const restores = () => usesOf(tests(), "actions/cache/restore").filter((step) => step.with?.path === "~/.cache/bazel-changed");

  test("waits for the release build of its run, and runs only when that succeeded", () => {
    const starts = (build: string, web_rust = "true") =>
      evaluate(tests().if?.replace(/\s+/g, " ").replace("!cancelled()", "true"), { needs: { select: { outputs: { web_rust } }, build: { result: build } } });

    expect(needsOf(tests())).toEqual(["select", "build"]);
    expect(tests().if).toContain("!cancelled()");
    expect([starts("success"), starts("failure"), starts("skipped"), starts("success", "false")]).toEqual([true, false, false, false]);
  });

  test("starts from the entry its run's release build saved, and from the one of master that build started from", () => {
    expect(restores().map((step) => [step.with?.key, step.with?.["restore-keys"], step.with?.["fail-on-cache-miss"]])).toEqual([
      ["${{ needs.build.outputs.x64-of-master }}", "${{ needs.build.outputs.x64-master }}", undefined],
      ["${{ needs.build.outputs.x64 }}", undefined, true],
    ]);
    expect(servedBy(stepsOf(tests()).find((step) => step.run?.includes("bazel-results-cache.ts")), {})).toBe(
      "bun scripts/bazel-results-cache.ts --dir /h/.cache/bazel-changed --port 8917 --read /h/.cache/bazel-changed-of-release-of-master",
    );
    expect(usesOf(tests(), "actions/cache/save")).toEqual([]);
  });

  test.each([
    ["the entry of master is the one the build started from", "a-1", "a-1", "--prebuilt"],
    ["on master, which needs none", "", "", "--prebuilt"],
    ["the entry of master is gone", "a-1", "a-2", ""],
  ])("builds Rust only when %s", (_, builtFrom, restored, argument) => {
    // Given
    const running = stepsOf(tests()).find((step) => step.run?.includes("bazel-web-rust.sh"));
    const context = { needs: { build: { outputs: { "x64-of-master": builtFrom } } }, steps: { "release-of-master": { outputs: { "cache-matched-key": restored } } } };
    const whole = evaluate(running?.env?.WHOLE?.replace(/\.([a-z0-9]+(?:-[a-z0-9]+)+)/g, "['$1']"), context);
    const dir = mkdtempSync(join(tmpdir(), "release-web-rust-"));

    // When
    mkdirSync(join(dir, "scripts"));
    writeFileSync(join(dir, "scripts/bazel-web-rust.sh"), 'echo "ran $*"\n', { mode: 0o755 });
    const { stdout } = spawnSync("bash", ["-e", "-c", (running?.run ?? "").replaceAll("scripts/bazel-web-rust.sh", "bash scripts/bazel-web-rust.sh")], { cwd: dir, env: { PATH: "/usr/bin:/bin", WHOLE: String(whole) }, encoding: "utf8" });
    rmSync(dir, { recursive: true, force: true });

    // Then
    expect(stdout.trim().split("\n").at(-1)?.trim()).toBe(`ran ${argument}`.trim());
  });

  test("takes its result from the job that does the work, and no other job has its name", () => {
    const named = readdirSync(WORKFLOWS)
      .filter((file) => file.endsWith(".yml"))
      .flatMap((file) => Object.entries(workflow(file).jobs).map(([key, of]) => [`${file}:${key}`, of.name ?? ""]))
      .filter(([, name]) => name === "Web tests with Rust programs" || name.includes("'Web tests with Rust programs'"));

    expect(named.map(([id]) => id)).toEqual([`${FILE}:web-rust-tests`]);
    expect(needsOf(check())).toEqual(["gate", "select", "build", "web-rust"]);
    expect(check().if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(check().env).toEqual({
      SELECTED: "${{ needs.select.result }}",
      WEB_RUST: "${{ needs.select.outputs.web_rust }}",
      OUTCOME: "${{ needs.web-rust.result }}",
    });
  });

  test.each([
    ["the suites passed", "success", "true", "success", 0],
    ["the change reaches no suite", "success", "false", "skipped", 0],
    ["a suite failed", "success", "true", "failure", 1],
    ["the build failed, so no suite ran", "success", "true", "skipped", 1],
    ["the selection failed", "failure", "", "skipped", 1],
    ["the selection gave no answer", "success", "", "skipped", 1],
  ])("%s: exit status as expected", (_, SELECTED, WEB_RUST, OUTCOME, status) => {
    expect(runStep(stepsOf(check())[0], { SELECTED, WEB_RUST, OUTCOME }).status).toBe(status);
  });

  test("a cancelled run leaves the check to the other run of the commit", () => {
    expect(evaluate(check().name, { results: ["success", "cancelled"] })).toBe("Web tests with Rust programs (cancelled run)");
    expect(evaluate(check().name, { results: ["success", "success"] })).toBe("Web tests with Rust programs");
  });
});

test("every run that saved an entry drops the ones it supersedes, unless it is a fork's, which may not", () => {
  // When
  const retention = job("results-retention") as Job & { permissions?: Record<string, string> };

  // Then
  const runs = (build: string, rigs: string, event = "pull_request", from = "uppin/tddy-coder") =>
    evaluate(retention.if?.replace(/\s+/g, " ").replace("!cancelled()", "true"), {
      needs: { build: { result: build }, rigs: { result: rigs } },
      github: { event_name: event, repository: "uppin/tddy-coder", event: { pull_request: { head: { repo: { full_name: from } } } } },
    });
  expect(needsOf(retention)).toEqual(["build", "rigs"]);
  expect(retention.if).toContain("!cancelled()");
  expect([runs("success", "skipped"), runs("skipped", "failure"), runs("success", "success", "push")]).toEqual([true, true, true]);
  expect([runs("skipped", "skipped"), runs("success", "success", "pull_request", "someone/tddy-coder")]).toEqual([false, false]);
  expect(commandsOf(retention)).toContain("bun scripts/bazel-cache.ts results-retention");
  expect(retention.permissions).toEqual({ actions: "write", contents: "read", "pull-requests": "read" });
});

describe("what master hands to the snapshot", () => {
  test("the binaries, the desktop app and the web bundle of the check, on a release run only", () => {
    const uploads = usesOf(job("build"), "actions/upload-artifact");

    expect(uploads.map((step) => step.with)).toEqual([
      { name: "tddy-release-${{ matrix.platform.triple }}", path: "release-set", "if-no-files-found": "error", "retention-days": 1 },
      { name: "tddy-desktop-${{ matrix.platform.triple }}", path: "target/release/tddy-desktop", "if-no-files-found": "error", "retention-days": 1 },
      { name: "tddy-web-dist", path: "web-dist", "if-no-files-found": "error", "retention-days": 1 },
    ]);
    expect(uploads.map((step) => step.if)).toEqual([
      ...uploads.slice(0, 2).map(() => "needs.gate.outputs.profile == 'release'"),
      "needs.gate.outputs.profile == 'release' && matrix.platform.triple == 'x86_64-unknown-linux-gnu'",
    ]);
    // The bundle artifact holds the files at the top, as the packaging jobs and the publisher read
    // them — staged with the script the releases on a developer's machine use too.
    expect(commandsOf(job("build"))).toContain("scripts/bazel-web-dist.sh --out web-dist");
    expect(commandsOf(job("build"))).toContain("bash scripts/stage-release-set.sh target/release release-set");
    expect(commandsOf(job("build"))).toContain("release-set/examples/echo_server");
  });

  test("the packages take them from the same run, and build no binary", () => {
    for (const { triple } of PLATFORMS) {
      // When
      const packages = Object.values(workflow().jobs).filter((of) => of.name === `Snapshot package (${triple})`);

      // Then
      expect(packages).toHaveLength(1);
      expect(needsOf(packages[0])).toEqual(["gate", "build"]);
      expect(usesOf(packages[0], "actions/download-artifact").map((step) => step.with?.name)).toEqual([`tddy-release-${triple}`, "tddy-web-dist"]);
      expect(commandsOf(packages[0])).not.toMatch(/bazel-bins|bun run build/);
    }
  });

  test("one web bundle of the commit goes into the packages, the desktop app and the release", () => {
    // Given: the build job compiles the desktop app against the bundle it built, and uploads the
    // bundle once, from the platform the packaging starts from.
    const bundle = job("web-bundle");
    expect(bundle).toEqual({});

    // The bundle is built with the binaries of the same commit, and no download feeds it in.
    expect(usesOf(job("build"), "actions/download-artifact")).toEqual([]);
    const stage = stepsOf(job("build")).find((step) => step.name === "Stage the web bundle");
    expect(stage?.if).toBe("needs.gate.outputs.profile == 'release' && matrix.platform.triple == 'x86_64-unknown-linux-gnu'");
    // It is built before anything is staged or uploaded.
    const order = stepsOf(job("build"));
    expect(order.findIndex((step) => step.id === "build")).toBeLessThan(order.findIndex((step) => step.name === "Stage the web bundle"));
  });

  test("the desktop jobs take the app from the same run, and only wrap it", () => {
    for (const { triple } of PLATFORMS) {
      const desktop = Object.values(workflow().jobs).find((of) => of.name === `Snapshot desktop (${triple})`) ?? {};
      expect(needsOf(desktop)).toEqual(["gate", "build"]);
      expect(usesOf(desktop, "actions/download-artifact").map((step) => step.with)).toEqual([{ name: `tddy-desktop-${triple}`, path: "target/release" }]);
      // The download restores no file mode.
      expect(commandsOf(desktop)).toMatch(/chmod 0755 target\/release\/tddy-desktop[\s\S]*scripts\/bundle-desktop\.sh/);
      expect(usesOf(desktop, "./.github/actions/bazel-setup")).toEqual([]);
    }
  });

  test("the packages and the desktop app are built in every release run, so on every push to master", () => {
    const packing = Object.values(workflow().jobs).filter((of) => /^(Snapshot) /.test(of.name ?? ""));

    expect(packing).toHaveLength(2 * PLATFORMS.length);
    for (const { name, if: condition } of packing) {
      expect([name, condition]).toEqual([name, "needs.gate.outputs.profile == 'release'"]);
    }
  });

  test("no other workflow builds release binaries or a bundle for the snapshot", () => {
    const others = ["ci.yml", "web.yml"].flatMap((file) => Object.values(workflow(file).jobs));

    expect(others.map((of) => of.name).filter((name) => /^(Snapshot|Rust build \(arm64\))/.test(name ?? ""))).toEqual([]);
    expect(JSON.stringify(others)).not.toMatch(/tddy-release-|tddy-web-dist/);
  });
});

test("CI runs the tests of the release build with the other script tests", () => {
  const scriptTests = commandsOf(workflow("ci.yml").jobs["generated-code"]);

  expect(scriptTests).toContain("./scripts/release-scope.test.ts");
  expect(scriptTests).toContain("./scripts/release-e2e-ci.test.ts");
  expect(scriptTests).toContain("./scripts/bazel-e2e.test.ts");
});
