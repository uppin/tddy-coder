import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { shardsFor } from "./bazel-changed-shards";

/**
 * The `Rust build`, `Rust tests` and `Rust lint` checks: a workflow of its own that compiles, lints and tests the changed
 * Rust code with Bazel on an Ubuntu runner. Bazel is the only thing that builds this repository's Rust, so this workflow
 * runs on every pull request.
 *
 * These assertions read the workflows as data (Bun.YAML), so they pin properties, not step text.
 */

type Step = { id?: string; name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown>; env?: Record<string, string> };
type Job = {
  name?: string;
  uses?: string;
  if?: string;
  needs?: string | string[];
  "runs-on"?: string;
  "timeout-minutes"?: number;
  permissions?: Record<string, string>;
  steps?: Step[];
};
type Workflow = {
  name: string;
  on: Record<string, unknown>;
  concurrency?: { group: string; "cancel-in-progress": boolean };
  permissions?: Record<string, string>;
  jobs: Record<string, Job>;
};

const ROOT = join(import.meta.dir, "..");

/** Every `BUILD.bazel` and `.bzl` file under `directory`, relative to the root, read from the disk. */
function buildFilesUnder(directory: string): string[] {
  return readdirSync(join(ROOT, directory), { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) return ["node_modules", "target"].includes(entry.name) ? [] : buildFilesUnder(path);
    return entry.isFile() && /\.(bazel|bzl)$/.test(entry.name) ? [path] : [];
  });
}
const WORKFLOWS = join(ROOT, ".github", "workflows");
const workflow = (file: string) => Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow;

const bazel = () => workflow("bazel.yml");
const job = (key: string): Job => {
  const found = bazel().jobs[key];
  expect(found).toBeDefined();
  return found;
};
/** The jobs that run Bazel on the tree, by key. */
const BAZEL_JOBS = ["bazel-changed", "bazel-changed-tests", "bazel-changed-host-tests", "bazel-changed-livekit-tests", "bazel-changed-lint", "bazel-cache"];
/** Of those, the ones that build, with the step that does. */
const BUILDS: [string, RegExp][] = [
  ["bazel-changed-tests", /scripts\/bazel-changed\.ts test/],
  ["bazel-changed-host-tests", /bazel-changed\.ts test --host-tools/],
  ["bazel-changed-livekit-tests", /bazel-changed\.ts test --livekit/],
];
/** Where the compile job leaves what it compiled for the lint and the tests of its own run. */
const CACHE = "~/.cache/bazel-changed";
const steps = (of: Job) => of.steps ?? [];
const allSteps = () => Object.values(bazel().jobs).flatMap(steps);
const indexRunning = (of: Job, pattern: RegExp) => steps(of).findIndex((step) => pattern.test(step.run ?? ""));
const stepRunning = (of: Job, pattern: RegExp) => steps(of).find((step) => pattern.test(step.run ?? ""));

describe("bun in the workflows", () => {
  /** The version of the bun that Bazel runs the web tests with. */
  const pinned = () => [...new Set([...readFileSync(join(ROOT, "MODULE.bazel"), "utf8").matchAll(/bun\/releases\/download\/bun-v([0-9.]+)\//g)].map(([, version]) => version))];
  /** The steps of every workflow and of every action of this repository, with the file they are in. */
  const everyStep = () => {
    const actions = readdirSync(join(ROOT, ".github", "actions")).map((name) => `.github/actions/${name}/action.yml`);
    const workflows = readdirSync(WORKFLOWS).filter((file) => /\.ya?ml$/.test(file));
    return [
      ...workflows.flatMap((file) => Object.entries(workflow(file).jobs).flatMap(([key, of]) => steps(of).map((step) => ({ at: `${file}: ${key}`, step })))),
      ...actions.flatMap((at) => (Bun.YAML.parse(readFileSync(join(ROOT, at), "utf8")) as { runs: { steps: Step[] } }).runs.steps.map((step) => ({ at, step }))),
    ];
  };

  test("every step that installs bun names the version MODULE.bazel pins, so a release of bun changes no check", () => {
    // Given
    const installs = everyStep().filter(({ step }) => step.uses?.startsWith("oven-sh/setup-bun@"));

    // When
    const others = installs.filter(({ step }) => step.with?.["bun-version"] !== pinned()[0]).map(({ at, step }) => `${at}: ${step.with?.["bun-version"] ?? "the newest"}`);

    // Then
    expect(pinned()).toHaveLength(1);
    expect(installs).not.toEqual([]);
    expect(others).toEqual([]);
  });
});

describe("the Bazel workflow", () => {
  test("is its own workflow, named Bazel, on pull requests, master pushes and dispatches", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.name).toBe("Bazel");
    expect(wf.on.pull_request).toEqual(workflow("ci.yml").on.pull_request);
    expect(wf.on.push).toEqual({ branches: ["master"] });
    expect(Object.keys(wf.on)).toContain("workflow_dispatch");
  });

  test("starts with the build gate, as every other check does", () => {
    // When
    const wf = bazel();

    // Then
    expect(wf.jobs.gate?.uses).toBe("./.github/workflows/build-gate.yml");
    expect(job("bazel-changed").needs).toBe("gate");
  });

  test("asks Bazel what changed whenever the gate builds, whatever the changed files are called", () => {
    // When
    const changed = job("bazel-changed");

    // Then
    expect(changed.needs).toBe("gate");
    expect(changed.if).toBe("needs.gate.outputs.build == 'true'");
  });

  test("runs on GitHub's Ubuntu 24.04 x86_64 runner, pinned rather than ubuntu-latest, with a bounded timeout", () => {
    // When
    const jobs = BAZEL_JOBS.map(job);

    // Then
    for (const of of jobs) {
      expect(of["runs-on"]).toBe("ubuntu-24.04");
      expect(of["timeout-minutes"]).toBeGreaterThan(0);
    }
  });

  test("installs no C toolchain: Bazel brings its own clang and libclang (#1369)", () => {
    // When
    const run = allSteps().map((step) => step.run ?? "").join("\n");

    // Then
    expect(run).not.toContain("apt.llvm.org");
    expect(run).not.toMatch(/\bclang\b|libclang/);
  });

  test.each(BUILDS)("%s installs only what Bazel does not deliver, before it builds", (key, build) => {
    // Given
    const of = job(key);

    // When
    const install = indexRunning(of, /apt-get install/);

    // Then
    expect(install).toBeGreaterThanOrEqual(0);
    expect(install).toBeLessThan(indexRunning(of, build));
    const words = (steps(of)[install].run ?? "").split(/\s+/);
    expect(words).toContain("pkg-config");
    // #1369's sysroot delivers these; webrtc-sys runs with no host pkg-config, so it never finds libva
    for (const pkg of ["libglib2.0-dev", "libpipewire-0.3-dev", "libspa-0.2-dev", "libwayland-dev", "libdrm-dev", "libegl-dev", "libgbm-dev", "libxcb1-dev", "libva-dev", "libfontconfig-dev"]) {
      expect(words).not.toContain(pkg);
    }
  });

  test("installs no WebKitGTK or GTK stack: tddy-desktop builds against a sysroot Bazel assembles", () => {
    // When
    const installs = allSteps().map((step) => step.run ?? "").filter((run) => /apt-get install/.test(run));
    const words = installs.join(" ").split(/\s+/);

    // Then
    for (const pkg of ["libwebkit2gtk-4.1-dev", "libjavascriptcoregtk-4.1-dev", "libsoup-3.0-dev", "libgtk-3-dev", "glib-networking", "librsvg2-dev", "libayatana-appindicator3-dev", "libcairo2-dev", "libpango1.0-dev", "libgdk-pixbuf-2.0-dev", "libatk1.0-dev"]) {
      expect(words).not.toContain(pkg);
    }
  });

  test("installs no zsh in any job: the one test that starts it gets it from Bazel (//bazel:zsh)", () => {
    // When
    const installs = allSteps().map((step) => step.run ?? "").filter((run) => run.includes("apt-get install"));

    // Then
    expect(installs.length).toBeGreaterThan(1);
    expect(installs.filter((run) => run.split(/\s+/).includes("zsh"))).toEqual([]);
  });

  // A shard of the changed tests links about 12 GB of programs and deletes each after its test, so it has the room.
  test.each(BUILDS.filter(([key]) => !["bazel-changed-tests", "bazel-changed-host-tests", "bazel-changed-livekit-tests"].includes(key)))("%s reclaims runner disk before the build", (key, build) => {
    // Given
    const of = job(key);

    // When
    const reclaim = indexRunning(of, /rm -rf \/usr\/share\/dotnet/);

    // Then
    expect(reclaim).toBeGreaterThanOrEqual(0);
    expect(reclaim).toBeLessThan(indexRunning(of, build));
  });

  test("the changed code is selected, then compiled", () => {
    // Given
    const changed = job("bazel-changed");

    // When
    const [select, install, build] = [/bazel-affected\.ts/, /apt-get install/, /bazel-changed\.ts build/].map((step) => indexRunning(changed, step));

    // Then
    expect(select).toBeGreaterThanOrEqual(0);
    expect(install).toBeGreaterThan(select);
    expect(build).toBeGreaterThan(install);
    for (const step of [install, build]) expect(steps(changed)[step].if).toBe("steps.scope.outputs.scope != 'none'");
  });

  const cacheStep = (of: Job, action: string) => steps(of).findIndex((step) => step.uses?.startsWith(`actions/cache/${action}@`) && step.with?.path === CACHE);
  /** What a script step of the compile job does, with the programs it starts replaced by a print of their arguments. */
  const ranBy = (pattern: RegExp, env: Record<string, string>) => {
    const dir = mkdtempSync(join(tmpdir(), "compile-"));
    const script = `bun() { echo "bun $@"; }; nohup() { echo "$@" > "$HOME/served"; }; curl() { :; }\n${stepRunning(job("bazel-changed"), pattern)?.run?.replaceAll('"$RUNNER_TEMP/results-cache.log"', "/dev/null")}\nwait`;
    const { stdout } = spawnSync("bash", ["-c", script], {
      cwd: dir,
      env: { PATH: process.env.PATH, HOME: dir, RUNNER_TEMP: "/t", GITHUB_OUTPUT: join(dir, "output"), RUNNER_OS: "Linux", RUNNER_ARCH: "X64", ImageOS: "u24", GITHUB_RUN_ID: "7", GITHUB_RUN_ATTEMPT: "1", ...env },
      encoding: "utf8",
    });
    const read = (file: string) => (existsSync(join(dir, file)) ? readFileSync(join(dir, file), "utf8").replaceAll(dir, "HOME") : "");
    return { stdout, output: read("output"), served: read("served") };
  };

  test("the compile job starts from the newest entry of master, and on a branch from that of its own runs too", () => {
    // Given
    const changed = job("bazel-changed");
    const restores = steps(changed).filter((step) => step.uses?.startsWith("actions/cache/restore@") && step.with?.path === CACHE);
    const [master, own] = restores.map((step) => steps(changed).indexOf(step));
    const aside = indexRunning(changed, /mv ~\/\.cache\/bazel-changed ~\/\.cache\/bazel-changed-of-master/);
    const serve = indexRunning(changed, /bazel-results-cache\.ts/);

    // Then
    expect(restores.map((step) => step.with?.["restore-keys"])).toEqual(["${{ steps.compiled.outputs.master }}\n${{ steps.compiled.outputs.before }}\n", "${{ steps.compiled.outputs.own }}"]);
    expect(restores[1].if).toBe("steps.scope.outputs.scope != 'none' && env.ON_MASTER != 'true'");
    expect([master, aside, own, serve]).toEqual([master, aside, own, serve].toSorted((a, b) => a - b));
  });

  test.each([
    ["on a pull request only reads master's entry, which its own is saved without", "false", "--read"],
    ["on master takes over what it uses of the entry before, so that its own is whole", "true", "--from"],
  ])("the compile job %s", (_, onMaster, option) => {
    // When
    const { served } = ranBy(/bazel-results-cache\.ts/, { ON_MASTER: onMaster });

    // Then
    expect(served).toBe(`bun scripts/bazel-results-cache.ts --dir HOME/.cache/bazel-changed --port 8917 ${option} HOME/.cache/bazel-changed-of-master\n`);
  });

  test("the compile job names the entry of master it started from, and none on master, whose own is whole", () => {
    // Given
    const changed = job("bazel-changed");
    const [master] = steps(changed).filter((step) => step.uses?.startsWith("actions/cache/restore@") && step.with?.path === CACHE);

    // Then
    expect(master.id).toBe("of-master");
    expect(changed.outputs?.["of-master"]).toBe("${{ env.ON_MASTER != 'true' && steps.of-master.outputs.cache-matched-key || '' }}");
  });

  test.each([
    ["a push to master", { ON_MASTER: "true", PULL_REQUEST: "", GITHUB_REF_NAME: "master" }, "master-"],
    ["a pull request", { ON_MASTER: "false", PULL_REQUEST: "144", GITHUB_REF_NAME: "144/merge" }, "pr-144-"],
    ["a dispatch on a branch", { ON_MASTER: "false", PULL_REQUEST: "", GITHUB_REF_NAME: "ci/a,b" }, "branch-ci-a-b-"],
  ])("%s has entries of its own, one per run", (_, env, of) => {
    // When
    const { output } = ranBy(/id=/, env);

    // Then
    const id = "bazel-changed-v2-Linux-X64-u24-";
    expect(output).toBe(`master=${id}master-\nbefore=bazel-changed-v1-Linux-X64-u24-\nown=${id}${of}\nkey=${id}${of}7-1\nentries=${id.slice(0, -1)}\nof=${of.slice(0, -1)}\n`);
  });

  test.each([
    ["a push to master compiles everything, so that its entry is whole", "true", ["bun scripts/bazel-affected.ts --all --query /t/bazel-query.jsonl --changed-out /t/everything", "bun scripts/bazel-changed.ts build --selection /t/everything"]],
    ["any other run compiles what its lint and tests need", "false", ["bun scripts/bazel-changed.ts build --selection /t/changed"]],
  ])("%s", (_, onMaster, commands) => {
    expect(ranBy(/bazel-changed\.ts build/, { ON_MASTER: onMaster }).stdout.trim().split("\n")).toEqual(commands);
  });

  test("a run that fails or is cancelled while it compiles saves too, except on master", () => {
    // Given
    const changed = job("bazel-changed");
    const tidy = indexRunning(changed, /-X POST 'http:\/\/127\.0\.0\.1:8917\/finish\?above=8000000000'/);
    const saved = cacheStep(changed, "save");

    // Then: a run cancelled before it compiles saves nothing, or an empty entry would become the newest
    expect(steps(changed).find((step) => step.id === "compile")?.run).toContain("bazel-changed.ts build");
    for (const step of [tidy, saved]) {
      expect(steps(changed)[step].if).toBe(
        "${{ always() && steps.compile.outcome != 'skipped' && (env.ON_MASTER != 'true' || steps.compile.outcome == 'success') }}",
      );
    }
  });

  test("the entry holds all that this run used, and the selection", () => {
    // Given
    const changed = job("bazel-changed");
    const tidy = indexRunning(changed, /\/finish/);
    const saved = cacheStep(changed, "save");

    // Then: Bazel fetches every result it finds, or the entry would lack the ones that only master's holds
    expect(stepRunning(changed, /remote_cache/)?.run).toContain("common --remote_download_outputs=all");
    expect(tidy).toBeGreaterThan(indexRunning(changed, /bazel-changed\.ts build/));
    expect(steps(changed)[tidy].run).toContain('cp -r "$RUNNER_TEMP/changed" ~/.cache/bazel-changed/selection');
    expect(saved).toBeGreaterThan(tidy);
    expect(steps(changed)[saved].with?.key).toBe("${{ steps.compiled.outputs.key }}");
    expect(changed.outputs?.compiled).toBe("${{ steps.compiled.outputs.key }}");
  });

  test("every run drops the entries that its own supersedes, unless it is a fork's, which may not", () => {
    // When
    const retention = job("bazel-changed-retention");

    // Then
    expect(retention.needs).toEqual(["bazel-changed", "bazel-changed-tests", "bazel-changed-host-tests", "bazel-changed-livekit-tests", "bazel-changed-lint"]);
    expect(retention.if).toContain("!cancelled()");
    expect(retention.if).toContain("github.event.pull_request.head.repo.full_name == github.repository");
    expect(indexRunning(retention, /^bun scripts\/bazel-cache\.ts results-retention$/)).toBeGreaterThan(-1);
  });

  test.each([
    ["bazel-changed-tests", /bazel-changed\.ts test .*--discard-tested/],
    ["bazel-changed-lint", /bazel-changed\.ts lint/],
  ])("%s waits for the compile job alone, and starts from exactly what that compiled", (key, work) => {
    // Given
    const follower = job(key);
    const restored = steps(follower).findIndex((step) => step.with?.key === "${{ needs.bazel-changed.outputs.compiled }}");

    // Then
    expect(follower.needs).toBe("bazel-changed");
    expect(follower.if).toBe("needs.bazel-changed.outputs.scope != 'none'");
    expect(steps(follower)[restored].with).toMatchObject({ key: "${{ needs.bazel-changed.outputs.compiled }}", "fail-on-cache-miss": true });
    expect(steps(follower)[restored].with).not.toHaveProperty("restore-keys");
    expect(restored).toBeLessThan(indexRunning(follower, work));
    expect(cacheStep(follower, "save")).toBe(-1);
  });

  test.each(["bazel-changed-tests", "bazel-changed-lint"])("%s also takes the entry of master that job started from, or the newest one when that is gone", (key) => {
    // Given
    const follower = job(key);
    const master = steps(follower).findIndex((step) => step.with?.key === "${{ needs.bazel-changed.outputs.of-master }}");
    const aside = indexRunning(follower, /mv ~\/\.cache\/bazel-changed ~\/\.cache\/bazel-changed-of-master/);
    const compiled = steps(follower).findIndex((step) => step.with?.key === "${{ needs.bazel-changed.outputs.compiled }}");

    // Then: without `fail-on-cache-miss`, so with neither Bazel compiles what is missing
    expect(steps(follower)[master].if).toBe("needs.bazel-changed.outputs.of-master != ''");
    expect(steps(follower)[master].with).toEqual({ path: CACHE, key: "${{ needs.bazel-changed.outputs.of-master }}", "restore-keys": "${{ needs.bazel-changed.outputs.entries }}-master-" });
    expect([master, aside, compiled]).toEqual([master, aside, compiled].toSorted((a, b) => a - b));
  });

  const RESULTS = "~/.cache/bazel-results";
  const resultsSteps = (of: Job, action: string) => steps(of).filter((step) => step.uses?.startsWith(`actions/cache/${action}@`) && step.with?.path === RESULTS);

  test.each([
    ["bazel-changed-tests", "tests-${{ matrix.shard }}", " --tests --run 7-2"],
    ["bazel-changed-lint", "lint-${{ matrix.shard }}", ""],
  ])("%s starts from the results of master and of the branch's own runs, and adds to those", (key, kind, flags) => {
    // Given
    const follower = job(key);
    const [master, own] = resultsSteps(follower, "restore");
    const serve = steps(follower).find((step) => /bazel-results-cache\.ts/.test(step.run ?? ""))?.run ?? "";
    const dir = mkdtempSync(join(tmpdir(), "serve-"));

    // When
    spawnSync("bash", ["-c", `nohup() { echo "$@" > served.txt; }; curl() { :; }\n${serve}\nwait`], {
      cwd: dir,
      env: { PATH: process.env.PATH, HOME: "/h", RUNNER_TEMP: dir, KIND: kind.replace("${{ matrix.shard }}", "3of6"), GITHUB_RUN_ID: "7", GITHUB_RUN_ATTEMPT: "2" },
    });

    // Then
    expect((follower as { env?: Record<string, string> }).env?.KIND).toBe(kind);
    expect(master.with?.["restore-keys"]).toBe("${{ needs.bazel-changed.outputs.entries }}-${{ env.KIND }}-master-");
    expect(own.with?.["restore-keys"]).toBe("${{ needs.bazel-changed.outputs.entries }}-${{ env.KIND }}-${{ needs.bazel-changed.outputs.of }}-");
    const order = [steps(follower).indexOf(master), indexRunning(follower, /mv ~\/\.cache\/bazel-results ~\/\.cache\/bazel-results-of-master/), steps(follower).indexOf(own), indexRunning(follower, /bazel-results-cache\.ts/)];
    expect(order).toEqual(order.toSorted((a, b) => a - b));
    expect(readFileSync(join(dir, "served.txt"), "utf8").trim()).toBe(
      `bun scripts/bazel-results-cache.ts --port 8917 --dir /h/.cache/bazel-results --from /h/.cache/bazel-results-of-master --read /h/.cache/bazel-changed --read /h/.cache/bazel-changed-of-master${flags}`,
    );
  });

  test.each(["bazel-changed-tests", "bazel-changed-lint"])("%s keeps its results after a failure and a cancellation too", (key) => {
    // Given
    const follower = job(key);
    const work = steps(follower).findIndex((step) => step.id === "work");
    const finish = indexRunning(follower, /finish\?above=2000000000/);
    const [saved] = resultsSteps(follower, "save");

    // Then
    expect(steps(follower)[work].run).toContain("scripts/bazel-changed.ts");
    expect(finish).toBeGreaterThan(work);
    expect(steps(follower).indexOf(saved)).toBeGreaterThan(finish);
    for (const step of [steps(follower)[finish], saved]) expect(step.if).toBe("${{ always() && steps.work.outcome != 'skipped' }}");
    expect(saved.with?.key).toEndWith("-${{ github.run_id }}-${{ github.run_attempt }}");
  });

  test("the changed targets are listed in a file of the run and dealt to shards, and so is what the test jobs build", () => {
    // Given
    const compiles = job("bazel-changed");
    const deal = stepRunning(compiles, /bazel-changed-shards\.ts/)?.run ?? "";
    const temp = mkdtempSync(join(tmpdir(), "deal-"));
    const tests = ["//p:a", "//p:b", "//p:c"];
    mkdirSync(join(temp, "changed"));
    writeFileSync(join(temp, "changed", "check.txt"), "//p:lib\n//p:a\n//p:b\n//p:c\n");
    writeFileSync(join(temp, "changed", "tests.txt"), tests.map((label) => `${label}\n`).join(""));
    writeFileSync(join(temp, "changed", "link.txt"), "//q:program\n");

    // When
    const { status } = spawnSync("bash", ["-c", deal], {
      cwd: join(import.meta.dir, ".."),
      env: { PATH: `${dirname(process.execPath)}:${process.env.PATH}`, RUNNER_TEMP: temp, GITHUB_OUTPUT: join(temp, "output") },
    });

    // Then
    expect(status).toBe(0);
    expect(readFileSync(join(temp, "output"), "utf8")).toBe(
      `test-shards=${JSON.stringify(shardsFor([...tests, "//q:program"], 6))}\nlint-shards=${JSON.stringify(shardsFor(["//p:lib", ...tests], 6))}\n`,
    );
    const upload = steps(compiles).find((step) => step.with?.name === "changed-targets");
    expect(upload?.uses).toStartWith("actions/upload-artifact@");
    expect(readFileSync(join(temp, "changed-targets", "changed-targets.txt"), "utf8")).toBe("//p:lib\n//p:a\n//p:b\n//p:c\n");
    expect(readFileSync(join(temp, "changed-targets", "changed-tests.txt"), "utf8")).toBe("//p:a\n//p:b\n//p:c\n");
    expect(readFileSync(join(temp, "changed-targets", "linked-dependents.txt"), "utf8")).toBe("//q:program\n");
  });

  test.each([
    ["bazel-changed-tests", "test-shards"],
    ["bazel-changed-lint", "lint-shards"],
  ])("each shard of %s is a job of its own, takes its own targets, and lets the others finish", (key, output) => {
    // Given
    const sharded = job(key) as Job & { strategy?: { "fail-fast"?: boolean; matrix?: { shard?: string } } };
    const work = steps(sharded).find((step) => step.id === "work") as { run?: string; env?: Record<string, string> };

    // Then
    expect((job("bazel-changed") as { outputs?: Record<string, string> }).outputs?.[output]).toBe(`\${{ steps.shards.outputs.${output} }}`);
    expect(sharded.strategy).toEqual({ "fail-fast": false, matrix: { shard: `\${{ fromJSON(needs.bazel-changed.outputs.${output}) }}` } });
    expect(work.env?.SHARD).toBe("${{ matrix.shard }}");
    expect(work.run).toContain('--shard "$SHARD"');
  });

  test("each shard of the tests leaves its report under the names scripts/ci-status.sh reads", () => {
    // Given
    const report = steps(job("bazel-changed-tests")).find((step) => step.uses?.startsWith("actions/upload-artifact@"));

    // Then
    expect(report?.with?.name).toBe("bazel-report-${{ matrix.shard }}");
    expect(report?.with?.path).toEndWith("/shard-${{ matrix.shard }}.txt");
  });

  test("a flaky test turns the check red, and its name is printed", async () => {
    // Given: the tests hand over which of them failed, and the results cache answers that one is flaky
    const follower = job("bazel-changed-tests");
    const finish = stepRunning(follower, /finish\?above/)?.run ?? "";
    const dir = mkdtempSync(join(tmpdir(), "finish-"));
    writeFileSync(join(dir, "failed-tests.txt"), "//p:a\n");
    let handedOver = "";
    const server = Bun.serve({
      port: 0,
      async fetch(request) {
        handedOver = await request.text();
        return new Response("::error::flaky: p/b\n", { status: 409 });
      },
    });

    // When
    const step = Bun.spawn(["bash", "-e", "-c", finish.replace("127.0.0.1:8917", `127.0.0.1:${server.port}`)], { env: { PATH: process.env.PATH, HOME: dir, RUNNER_TEMP: dir }, stdout: "pipe", stderr: "pipe" });
    const [exitCode, stdout] = [await step.exited, await new Response(step.stdout).text()];
    server.stop(true);

    // Then
    expect(steps(follower).find((step) => step.id === "work")?.run).toContain('--failed-tests "$RUNNER_TEMP/failed-tests.txt"');
    expect(handedOver).toBe("//p:a\n");
    expect(stdout).toContain("::error::flaky: p/b\n");
    expect(exitCode).not.toBe(0);
  });

  test("the compile job hands its lock file to every job that works on what it compiled, before Bazel starts there", () => {
    // Given a compile job that ran Bazel, so it has a lock file
    const home = mkdtempSync(join(tmpdir(), "lock-"));
    const [compiled, follows] = ["compiled", "follows"].map((name) => join(home, name));
    for (const dir of [compiled, follows, join(home, "changed"), join(home, ".cache/bazel-changed")]) mkdirSync(dir, { recursive: true });
    writeFileSync(join(compiled, "MODULE.bazel.lock"), "resolved");
    const runIn = (cwd: string, script = "exit 3") =>
      spawnSync("bash", ["-e", "-c", `curl() { :; }\n${script}`], { cwd, env: { PATH: process.env.PATH, HOME: home, RUNNER_TEMP: home } });
    const takesCompiled = (step: Step) => step.name === "Take what was compiled";
    const followers = Object.values(workflow("bazel.yml").jobs).filter((of) => steps(of).some(takesCompiled));

    // When
    runIn(compiled, stepRunning(job("bazel-changed"), /bazel-changed\/selection/)?.run);
    const taken = followers.map((of) => {
      rmSync(join(follows, "MODULE.bazel.lock"), { force: true });
      runIn(follows, steps(of)[steps(of).findIndex(takesCompiled) + 1].run);
      return existsSync(join(follows, "MODULE.bazel.lock")) && readFileSync(join(follows, "MODULE.bazel.lock"), "utf8");
    });

    // Then
    expect(followers.length).toBeGreaterThanOrEqual(3);
    expect(taken).toEqual(followers.map(() => "resolved"));
    for (const of of followers) {
      expect(steps(of).findIndex(takesCompiled)).toBeLessThan(indexRunning(of, /bazel-changed\.ts|bazel-run\.sh/));
    }
    rmSync(home, { recursive: true });
  });

  test("the tests' programs are not fetched, but linked again when a test has to run", () => {
    // When
    const settings = stepRunning(job("bazel-changed-tests"), /rewind_lost_inputs/)?.run ?? "";

    // Then: with uploads in the background, a program could be deleted before it was read
    for (const flag of ["--remote_download_outputs=minimal", "--remote_download_regex=.*/testlogs/.*", "--rewind_lost_inputs", "--noremote_cache_async"]) {
      expect(settings).toContain(`echo 'test ${flag}'`);
    }
  });

  /** The range the selection step picks, with the scripts it runs replaced by a print of their arguments. */
  const rangeFor = (env: { EVENT: string; REF: string; PASSED?: string }) => {
    const select = stepRunning(job("bazel-changed"), /bazel-affected\.ts/)?.run ?? "";
    const out = join(mkdtempSync(join(tmpdir(), "select-")), "output");
    const script = `bun() { echo "$@"; }; gh() { echo "\${PASSED:-}"; }\n${select}`;
    spawnSync("bash", ["-c", script], { env: { PATH: process.env.PATH, RUNNER_TEMP: "/t", GITHUB_OUTPUT: out, GITHUB_REPOSITORY: "o/r", HEAD: "head", ...env } });
    return /bazel-affected\.ts (.*) --query/.exec(readFileSync(out, "utf8"))?.[1];
  };

  test.each([
    ["a pull request is compared with master", { EVENT: "pull_request", REF: "refs/pull/1/merge" }, "--master origin/master --head head"],
    ["a push to master is compared with the last commit that passed", { EVENT: "push", REF: "refs/heads/master", PASSED: "passed" }, "--master passed --head head"],
    ["a push to master takes everything when none has passed", { EVENT: "push", REF: "refs/heads/master" }, "--all"],
    ["a manual run on master takes everything", { EVENT: "workflow_dispatch", REF: "refs/heads/master" }, "--all"],
  ])("%s", (_, env, range) => {
    expect(rangeFor(env)).toBe(range);
  });

  test("checks out the full history, which the cumulative diff from origin/master needs", () => {
    // When
    const checkout = steps(job("bazel-changed")).find((step) => (step.uses ?? "").startsWith("actions/checkout"));

    // Then
    expect(checkout?.with?.["fetch-depth"]).toBe(0);
  });

  test.each(BAZEL_JOBS)("%s turns on the ci Bazel config through the untracked user.bazelrc", (key) => {
    // When
    const step = stepRunning(job(key), /user\.bazelrc/);

    // Then
    expect(step?.run).toContain("--config=ci");
  });

  test("selects with bazel-affected from the workspace query", () => {
    // When
    const query = indexRunning(job("bazel-changed"), /bazel\b.*query\b.*--output=streamed_jsonproto/);
    const select = indexRunning(job("bazel-changed"), /bun scripts\/bazel-affected\.ts/);

    // Then
    expect(query).toBeGreaterThanOrEqual(0);
    expect(select).toBeGreaterThan(query);
  });

  test("asks for no more than read access, and for actions write in the retention jobs alone", () => {
    // When
    const { permissions, jobs } = bazel();
    const widened = Object.entries(jobs).flatMap(([key, of]) => (of.permissions ? [[key, of.permissions]] : []));

    // Then
    expect(permissions).toEqual({ contents: "read", "pull-requests": "read" });
    expect(Object.fromEntries(widened)).toEqual({
      "bazel-changed": { actions: "read", contents: "read" },
      "bazel-cache-retention": { actions: "write", contents: "read" },
      "bazel-changed-retention": { actions: "write", contents: "read", "pull-requests": "read" },
    });
  });

  test("a test that fails once fails the check: Bazel never runs it again", () => {
    // Given: Bazel retries on this flag, or when a target is marked flaky
    const buildFiles = ["bazel", "packages", "tools"].flatMap(buildFilesUnder);

    // When
    const retried = [".bazelrc", ".github/workflows/bazel.yml", "scripts/bazel-acceptance.sh", "scripts/bazel-run.sh", "BUILD.bazel", "MODULE.bazel", ...buildFiles]
      .filter((file) => /flaky_test_attempts|\bflaky\s*=/.test(readFileSync(join(ROOT, file), "utf8")));

    // Then
    expect(buildFiles).toContain("bazel/rust.bzl");
    expect(buildFiles).toContain("packages/tddy-core/BUILD.bazel");
    expect(retried).toEqual([]);
  });

  test("saves the downloads once, what was compiled once, and the results of the lint and of the tests", () => {
    // When
    const saves = allSteps().filter((step) => (step.uses ?? "").startsWith("actions/cache/save"));

    // Then
    expect(saves.map((step) => step.with?.path).sort()).toEqual([CACHE, "~/.cache/bazel-repository-cache", "~/.cache/bazel-results", "~/.cache/bazel-results", "~/.cache/bazel-results", "~/.cache/bazel-results"]);
  });

  test("a dispatch only restores the downloads; nothing but a master push saves them", () => {
    // When
    const saves = allSteps().filter((step) => (step.uses ?? "").startsWith("actions/cache/save") && ![CACHE, "~/.cache/bazel-results"].includes(String(step.with?.path)));

    // Then
    expect(saves.length).toBeGreaterThan(0);
    for (const save of saves) {
      expect(save.if ?? "").toContain("github.event_name == 'push'");
      expect(save.if ?? "").toContain("refs/heads/master");
    }
  });
});

describe("the job for the tests that need host tools", () => {
  const KEY = "bazel-changed-host-tests";
  type Hosted = Job & { name?: string; env?: Record<string, string>; strategy?: unknown; outputs?: Record<string, string> };
  const hosted = () => job(KEY) as Hosted;
  const work = () => steps(hosted()).find((step) => step.id === "work")?.run ?? "";

  test("is one job of its own, after the compile job, and runs only when there is such a test", () => {
    // Then
    expect(hosted().name).toBe("Test changed Rust code with host tools");
    expect(hosted().needs).toBe("bazel-changed");
    expect(hosted().if).toBe("needs.bazel-changed.outputs.host-tests == 'true'");
    expect(hosted().strategy).toBeUndefined();
    expect(hosted()["timeout-minutes"]).toBe(60);
    expect(hosted().env).toEqual({ KIND: "tests-host-tools" });
  });

  test.each([
    ["a list with a test", "//p:a\n", "true"],
    ["an empty list", "", "false"],
  ])("the compile job says whether to start it, and keeps the list: %s", (_, list, expected) => {
    // Given
    const compiles = job("bazel-changed") as Hosted;
    const temp = mkdtempSync(join(tmpdir(), "host-"));
    mkdirSync(join(temp, "changed"));
    mkdirSync(join(temp, "changed-targets"));
    writeFileSync(join(temp, "changed", "host-tests.txt"), list);
    const say = steps(compiles).find((step) => step.id === "host");

    // When
    const { status } = spawnSync("bash", ["-e", "-c", say?.run ?? "exit 3"], {
      env: { PATH: process.env.PATH, RUNNER_TEMP: temp, GITHUB_OUTPUT: join(temp, "output") },
    });

    // Then
    expect(status).toBe(0);
    expect(say?.if).toBe("steps.scope.outputs.scope != 'none'");
    expect(readFileSync(join(temp, "output"), "utf8")).toBe(`host-tests=${expected}\n`);
    expect(readFileSync(join(temp, "changed-targets", "host-tests.txt"), "utf8")).toBe(list);
    expect(compiles.outputs?.["host-tests"]).toBe("${{ steps.host.outputs.host-tests }}");
    expect(steps(compiles).indexOf(say as Step)).toBeLessThan(steps(compiles).findIndex((step) => step.with?.name === "changed-targets"));
  });

  test("installs the host's tools and lifts the user-namespace restriction before it runs the tests", () => {
    // Given
    const before = steps(hosted()).slice(0, steps(hosted()).findIndex((step) => step.id === "work")).map((step) => step.run ?? "");

    // Then
    const installed = before.filter((run) => run.includes("apt-get install")).join(" ").split(/\s+/);
    expect(installed).toEqual(expect.arrayContaining(["pkg-config", "tmux", "openssh-client", "openssh-server"]));
    for (const pkg of ["ripgrep", "xorriso"]) expect(installed).not.toContain(pkg);
    expect(before.join("\n")).toContain("sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0");
  });

  test("starts the Bazel server inside a unit with a delegated cgroup, with the runner's PATH and HOME", () => {
    // Given: the programs the step starts, replaced by a record of their arguments
    const dir = mkdtempSync(join(tmpdir(), "unit-"));
    mkdirSync(join(dir, "scripts"));
    writeFileSync(join(dir, "scripts/bazel-run.sh"), `#!/bin/sh\necho "bazel-run $*" >> started\n`, { mode: 0o755 });
    const script = `sudo() { echo "sudo $*" >> started; }; id() { echo runner; }; command() { echo /home/runner/.bun/bin/bun; }\n${work()}`;

    // When
    const { status } = spawnSync("bash", ["-e", "-c", script], { cwd: dir, env: { PATH: "/a:/usr/bin:/bin", HOME: "/home/runner", RUNNER_TEMP: "/t" } });

    // Then
    expect(status).toBe(0);
    expect(readFileSync(join(dir, "started"), "utf8").split("\n")).toEqual([
      "bazel-run shutdown",
      "sudo systemd-run --pipe --wait --collect --quiet --same-dir -p Delegate=yes -p User=runner -p LimitNOFILE=65536 -p TasksMax=infinity --setenv=HOME=/home/runner --setenv=PATH=/a:/usr/bin:/bin -- /home/runner/.bun/bin/bun scripts/bazel-changed.ts test --host-tools --selection /home/runner/.cache/bazel-changed/selection --discard-tested --failed-tests /t/failed-tests.txt",
      "",
    ]);
  });

  test("starts from what was compiled, and keeps results as the test shards do", () => {
    // Given
    const uses = steps(hosted());
    const shards = steps(job("bazel-changed-tests"));
    const shared = shards.filter((step) => ["Take what was compiled", "Serve all of it to Bazel, and collect the new results", "Fail on a flaky test, and drop the oldest results above 2 GB", "Keep the results for later runs"].includes(step.name ?? ""));

    // Then
    expect(shared).toHaveLength(4);
    for (const step of shared) expect(uses).toContainEqual(step);
  });

  test("leaves its report where scripts/ci-status.sh reads it", () => {
    // Given
    const report = steps(hosted()).find((step) => step.uses?.startsWith("actions/upload-artifact@"));

    // Then
    expect(report?.with?.name).toBe("bazel-report-host-tools");
    expect(report?.with?.path).toEndWith("/host-tools.txt");
    expect(stepRunning(hosted(), /bazel-junit\.ts/)?.run).toContain('--summary "$RUNNER_TEMP/bazel-report/host-tools.txt"');
  });

  const summary = () => bazel().jobs["rust-host-tests"] as Hosted;

  test("has a check of its own, which no required check needs or is named like", () => {
    // Given
    const required = ["rust-build", "rust-tests", "rust-lint"].map((key) => job(key));

    // Then
    expect(summary().needs).toEqual(["gate", "bazel-changed", KEY]);
    expect(summary().if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(summary().name).toBe("${{ contains(needs.*.result, 'cancelled') && 'Rust tests with host tools (cancelled run)' || 'Rust tests with host tools' }}");
    expect(steps(summary())).toEqual(steps(job("rust-tests")));
    expect(summary().env).toEqual({
      OUTCOME: "${{ needs.bazel-changed.outputs.host-tests == 'true' && needs.bazel-changed-host-tests.result || needs.bazel-changed.result }}",
    });
    for (const check of required) expect([check.needs].flat().filter((need) => /host/.test(String(need)))).toEqual([]);
  });

  /** What the check does when the jobs ended like this. */
  const checkWhen = (compile: string, selected: string, tests: string) => {
    const evaluate = new Function("selected", "tests", "compile", "return selected === 'true' && tests || compile;");
    return spawnSync("bash", ["-e", "-c", steps(summary())[0].run ?? ""], {
      env: { PATH: process.env.PATH, BUILD: compile, SCOPE: "changed", OUTCOME: evaluate(selected, tests, compile) },
    }).status;
  };

  test.each([
    ["nothing was selected", "success", "false", "skipped", 0],
    ["no Rust code changed", "success", "", "skipped", 0],
    ["the tests passed", "success", "true", "success", 0],
    ["the tests failed", "success", "true", "failure", 1],
    ["the compile job failed", "failure", "true", "skipped", 1],
  ])("the check, when %s", (_, compile, selected, tests, status) => {
    expect(checkWhen(compile, selected, tests)).toBe(status);
  });
});

describe("the job for the tests that need LiveKit", () => {
  const KEY = "bazel-changed-livekit-tests";
  type WithServer = Job & { name?: string; env?: Record<string, string>; strategy?: unknown; outputs?: Record<string, string> };
  const withServer = () => job(KEY) as WithServer;
  const runs = () => steps(withServer()).map((step) => step.run ?? "");

  test("is one job of its own, after the compile job, and runs only when there is such a test", () => {
    // Then
    expect(withServer().name).toBe("Test changed Rust code with LiveKit");
    expect(withServer().needs).toBe("bazel-changed");
    expect(withServer().if).toBe("needs.bazel-changed.outputs.livekit-tests == 'true'");
    expect(withServer().strategy).toBeUndefined();
    expect(withServer()["timeout-minutes"]).toBe(60);
    expect(withServer().env).toEqual({ KIND: "tests-livekit" });
  });

  test.each([
    ["a list with a test", "//p:a\n", "true"],
    ["an empty list", "", "false"],
  ])("the compile job says whether to start it, and keeps the list: %s", (_, list, expected) => {
    // Given
    const compiles = job("bazel-changed") as WithServer;
    const temp = mkdtempSync(join(tmpdir(), "livekit-"));
    mkdirSync(join(temp, "changed"));
    mkdirSync(join(temp, "changed-targets"));
    writeFileSync(join(temp, "changed", "livekit-tests.txt"), list);
    const say = steps(compiles).find((step) => step.id === "livekit");

    // When
    const { status } = spawnSync("bash", ["-e", "-c", say?.run ?? "exit 3"], {
      env: { PATH: process.env.PATH, RUNNER_TEMP: temp, GITHUB_OUTPUT: join(temp, "output") },
    });

    // Then
    expect(status).toBe(0);
    expect(say?.if).toBe("steps.scope.outputs.scope != 'none'");
    expect(readFileSync(join(temp, "output"), "utf8")).toBe(`livekit-tests=${expected}\n`);
    expect(readFileSync(join(temp, "changed-targets", "livekit-tests.txt"), "utf8")).toBe(list);
    expect(compiles.outputs?.["livekit-tests"]).toBe("${{ steps.livekit.outputs.livekit-tests }}");
    expect(steps(compiles).indexOf(say as Step)).toBeLessThan(steps(compiles).findIndex((step) => step.with?.name === "changed-targets"));
  });

  test("runs them through bazel-changed.ts, and takes nothing of the host that they do not need", () => {
    // Then
    expect(steps(withServer()).find((step) => step.id === "work")?.run).toBe(
      'bun scripts/bazel-changed.ts test --livekit --selection ~/.cache/bazel-changed/selection --discard-tested --failed-tests "$RUNNER_TEMP/failed-tests.txt"',
    );
    expect(runs().join("\n")).not.toMatch(/tmux|openssh|systemd-run|docker/);
  });

  test("starts from what was compiled, and keeps results as the test shards do", () => {
    // Given
    const shared = steps(job("bazel-changed-tests")).filter((step) => ["Take what was compiled", "Serve all of it to Bazel, and collect the new results", "Fail on a flaky test, and drop the oldest results above 2 GB", "Keep the results for later runs"].includes(step.name ?? ""));

    // Then
    expect(shared).toHaveLength(4);
    for (const step of shared) expect(steps(withServer())).toContainEqual(step);
  });

  test("leaves its report where scripts/ci-status.sh reads it", () => {
    // Given
    const report = steps(withServer()).find((step) => step.uses?.startsWith("actions/upload-artifact@"));

    // Then
    expect(report?.with?.name).toBe("bazel-report-livekit");
    expect(report?.with?.path).toEndWith("/livekit.txt");
    expect(stepRunning(withServer(), /bazel-junit\.ts/)?.run).toContain('--summary "$RUNNER_TEMP/bazel-report/livekit.txt"');
  });

  test("has a check of its own, which no required check needs or is named like", () => {
    // Given
    const summary = bazel().jobs["rust-livekit-tests"] as WithServer;
    const required = ["rust-build", "rust-tests", "rust-lint"].map((key) => job(key));

    // Then
    expect(summary.needs).toEqual(["gate", "bazel-changed", KEY]);
    expect(summary.if).toBe("${{ always() && needs.gate.outputs.build != 'false' }}");
    expect(summary.name).toBe("${{ contains(needs.*.result, 'cancelled') && 'Rust LiveKit e2e tests (cancelled run)' || 'Rust LiveKit e2e tests' }}");
    expect(steps(summary)).toEqual(steps(job("rust-tests")));
    expect(summary.env).toEqual({
      OUTCOME: "${{ needs.bazel-changed.outputs.livekit-tests == 'true' && needs.bazel-changed-livekit-tests.result || needs.bazel-changed.result }}",
    });
    for (const check of required) expect([check.needs].flat().filter((need) => /livekit/.test(String(need)))).toEqual([]);
  });
});

describe("around the Bazel workflow", () => {
  test("the snapshot release waits for it", () => {
    // When
    const trigger = workflow("snapshot.yml").on.workflow_run as { workflows: string[] };

    // Then
    expect(trigger.workflows).toContain("Bazel");
  });

  /** The workflows a comment-driven workflow dispatches, in order. */
  const dispatchedBy = (file: string) =>
    Object.values(workflow(file).jobs)
      .flatMap(steps)
      .flatMap((step) => [...(step.run ?? "").matchAll(/^\s*gh workflow run (\S+)/gm)].map((match) => match[1]));

  test("#forcebuild starts it with the rest: CI, Bazel, then the VM tests", () => {
    expect(dispatchedBy("forcebuild.yml")).toEqual(["ci.yml", "bazel.yml", "vm-tests.yml"]);
  });

  test.each([
    ["active", ["ci.yml", "bazel.yml", "vm-tests.yml"]],
    ["disabled_manually", ["ci.yml", "bazel.yml"]],
  ])("#forcebuild succeeds while the VM tests workflow is %s, and starts it only when it is switched on", (state, started) => {
    // Given a `gh` that refuses to dispatch a workflow that is switched off, as GitHub does
    const dir = mkdtempSync(join(tmpdir(), "forcebuild-"));
    writeFileSync(
      join(dir, "gh"),
      `#!/usr/bin/env bash
case "$1 $2" in
  "pr view") echo "feature/a false" ;;
  "api repos/a/b/actions/workflows/vm-tests.yml") echo ${state} ;;
  "workflow run") [ "$3" != vm-tests.yml ] || [ ${state} = active ] || exit 1; echo "$3" >> "${dir}/started" ;;
  *) exit 2 ;;
esac
`,
      { mode: 0o755 },
    );
    const dispatch = steps(workflow("forcebuild.yml").jobs.forcebuild).find((step) => step.id === "dispatch");

    // When
    const result = spawnSync("bash", ["-c", dispatch?.run ?? "exit 3"], {
      env: { PATH: `${dir}:${process.env.PATH}`, REPO: "a/b", PR: "1" },
      encoding: "utf8",
    });

    // Then
    expect(result.status).toBe(0);
    expect(readFileSync(join(dir, "started"), "utf8").trim().split("\n")).toEqual(started);
    rmSync(dir, { recursive: true });
  });

  test("CI's script tests run the Bazel check's tests", () => {
    // When
    const scriptTests = steps(workflow("ci.yml").jobs["generated-code"]).find((step) => step.name === "CI script tests");

    // Then
    for (const name of ["affected", "ci", "junit", "lint"]) {
      expect(scriptTests?.run).toContain(`./scripts/bazel-${name}.test.ts`);
    }
  });

  test(".bazelrc gives every host the hours a cold crate fetch takes on a slow link, with no user.bazelrc", () => {
    // Given
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // When
    const seconds = Number(bazelrc.match(/^common --repo_env=CARGO_BAZEL_TIMEOUT=(\d+)$/m)?.[1]);

    // Then
    expect(seconds).toBeGreaterThanOrEqual(4 * 60 * 60);
  });

  test(".bazelrc carries a ci config with download retries", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then
    expect(bazelrc).toMatch(/^common:ci --experimental_repository_downloader_retries=\d+$/m);
  });

  test("the cxx runtime webrtc-sys's Linux build script compiles is the cxx version in Cargo.lock", () => {
    // Given
    const lock = readFileSync(join(ROOT, "Cargo.lock"), "utf8");
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const locked = lock.match(/^name = "cxx"\nversion = "([^"]+)"$/m)?.[1];

    // When
    const pinned = [...module.matchAll(/@crates__cxx-([0-9][^/]*)\/\//g)].map((match) => match[1]);

    // Then
    expect(locked).toBeDefined();
    expect(pinned.length).toBeGreaterThan(0);
    for (const version of pinned) expect(version).toBe(locked);
  });

  test("webrtc-sys's DEP_CXXBRIDGE1_HEADER is the bare execpath, which rules_rust already makes absolute", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");

    // When
    const value = module.match(/"DEP_CXXBRIDGE1_HEADER": "([^"]+)"/)?.[1];

    // Then: a `$${pwd}/` prefix doubles the execroot ("<execroot>//<execroot>/external/...")
    expect(value).toMatch(/^\$\(execpath @crates__cxx-[^/]+\/\/:include\/cxx\.h\)$/);
  });

  test("every patch a crate annotation applies is a file in //bazel that //bazel exports", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const build = readFileSync(join(ROOT, "bazel", "BUILD.bazel"), "utf8");

    // When
    const patches = [...module.matchAll(/"@@\/\/bazel:([^"]+\.patch)"/g)].map((match) => match[1]);

    // Then: webrtc-sys's OUT_DIR links and Linux C++ driver mode, then #1369's hermetic-sysroot set
    expect(patches).toEqual([
      "webrtc-sys-out-dir.patch",
      "webrtc-sys-linux-cxx-driver.patch",
      "khronos-api-relative-paths.patch",
      "khronos-egl-no-pkg-config.patch",
      "wayland-sys-no-pkg-config.patch",
      "libspa-sys-manifest-dir.patch",
      "scratch-out-dir-at-run-time.patch",
    ]);
    for (const patch of patches) {
      expect(existsSync(join(ROOT, "bazel", patch))).toBe(true);
      expect(build).toContain(`"${patch}"`);
    }
  });

  test("what build scripts compile does not name the sandbox it was compiled in, so two builds of it are the same bytes", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const build = readFileSync(join(ROOT, "bazel", "BUILD.bazel"), "utf8");

    // When
    const override = module.match(/^single_version_override\(\n {4}module_name = "rules_rust",[\s\S]*?^\)/m)?.[0];
    const patch = readFileSync(join(ROOT, "bazel", "rules-rust-c-prefix-map.patch"), "utf8");
    const added = patch.split("\n").filter((line) => /^\+ *env\[/.test(line));

    // Then: the sandbox directory is another one in every run
    expect(override).toContain('patches = ["//bazel:rules-rust-c-prefix-map.patch"]');
    expect(build).toContain('"rules-rust-c-prefix-map.patch"');
    expect(added).toHaveLength(2);
    for (const line of added) expect(line).toContain('"-ffile-prefix-map=${pwd}=."');
  });

  test("webrtc-sys names the objects of its generated C++ by paths below the exec root, so two builds hold the same files", () => {
    // Given: `cc` puts a hash of the source's directory in each object's name, and takes off only CARGO_MANIFEST_DIR
    const patch = readFileSync(join(ROOT, "bazel", "webrtc-sys-out-dir.patch"), "utf8");
    const lines = patch.split("\n").map((line) => line.slice(1).trim());

    // When
    const toExecRoot = lines.indexOf('env::set_var("CARGO_MANIFEST_DIR", exec_root);');
    const compiled = lines.indexOf('builder.warnings(false).compile("webrtcsys-cxx");');
    const putBack = lines.indexOf('env::set_var("CARGO_MANIFEST_DIR", manifest_dir);');

    // Then: only while it compiles; the script reads its own directory again later
    expect(toExecRoot).toBeGreaterThan(-1);
    expect(compiled).toBeGreaterThan(toExecRoot);
    expect(putBack).toBeGreaterThan(compiled);
  });

  test("every bindgen build script runs with include-path detection off, so no host clang's headers leak in", () => {
    // Given
    const module = readFileSync(join(ROOT, "MODULE.bazel"), "utf8");
    const annotations = module.split(/^crate\.annotation\(/m).slice(1);

    // When
    const bindgen = annotations.filter((block) => block.includes('"BINDGEN_EXTRA_CLANG_ARGS"'));

    // Then: the ubuntu-24.04 runner's /usr/bin/clang put its builtin headers behind libclang 11's
    // (`unknown type name 'intmax_t'`); a CLANG_PATH that is not an executable falls through to PATH
    expect(bindgen.map((block) => block.match(/crate = "([^"]+)"/)?.[1])).toEqual(["libspa-sys", "pipewire-sys"]);
    for (const block of bindgen) expect(block).toContain('"CLANG_PATH": "/bin/false"');
  });

  test("the ci config skips no incompatible target: every target in the selection builds on Linux", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then: a label the selection names that cannot build on the runner fails the check, rather than passing unbuilt
    expect(bazelrc).not.toContain("--skip_incompatible_explicit_targets");
  });

  test("the ci config turns the disk cache off, so the runner holds one copy of every output", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then: with the host disk cache on, the full selection filled the runner's 108 GB at action 12,172
    // of 12,751; developer hosts keep their shared cache
    expect(bazelrc).toMatch(/^common:ci --disk_cache=$/m);
    expect(bazelrc).toMatch(/^common --disk_cache=~\/\.cache\/bazel-disk-cache$/m);
  });

  test(".bazelrc names no host C compiler, so the C toolchain is the one Bazel delivers", () => {
    // When
    const bazelrc = readFileSync(join(ROOT, ".bazelrc"), "utf8");

    // Then
    expect(bazelrc).not.toMatch(/--repo_env=CC=/);
  });
});
