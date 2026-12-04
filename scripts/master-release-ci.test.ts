import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Master builds, tests and hands on RELEASE binaries; pull requests keep building debug.
 *
 * The build gate decides the profile once (`needs.gate.outputs.profile`: `debug` | `release`, also
 * the `target/` subdirectory name) and every Rust job reads it. A release run keeps no cargo cache —
 * only its final binaries leave the job — while check-less "Cache feed" jobs keep writing the debug
 * caches pull requests restore.
 *
 * These assertions read the workflows as data (Bun.YAML), so they pin properties, not step text.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-master-release-ci.md (#snapshot 2/4)
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown>; env?: Record<string, string> };
type Job = { name?: string; if?: string; needs?: string | string[]; env?: Record<string, string>; strategy?: { matrix?: Record<string, unknown> }; steps?: Step[] };
type Workflow = { on: Record<string, unknown>; jobs: Record<string, Job> };

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");
const workflow = (file: string) => Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow;

const PROFILE = "needs.gate.outputs.profile";
const RELEASE_ONLY = `${PROFILE} == 'release'`;
const DEBUG_ONLY = `${PROFILE} == 'debug'`;

/** Compiles Rust only to time the compile, on a manual dispatch; it ships and tests nothing. */
const NOT_PROFILE_BEARING = new Set(["rust-compile-timings"]);

const isCacheFeed = (job: Job) => (job.name ?? "").startsWith("Cache feed");
const compilesRust = (job: Job) => (job.steps ?? []).some((step) => /cargo (build|nextest|test)\b/.test(step.run ?? ""));
const rustCacheSteps = (job: Job) => (job.steps ?? []).filter((step) => (step.uses ?? "").startsWith("Swatinem/rust-cache"));
const stepNamed = (job: Job, name: string) => (job.steps ?? []).find((step) => step.name === name);
const uploadsOf = (job: Job) => (job.steps ?? []).filter((step) => (step.uses ?? "").startsWith("actions/upload-artifact"));

function rustJobs(): Array<[string, Job]> {
  return ["ci.yml", "web.yml"].flatMap((file) =>
    Object.entries(workflow(file).jobs)
      .filter(([id, job]) => !NOT_PROFILE_BEARING.has(id) && !isCacheFeed(job) && compilesRust(job))
      .map(([id, job]): [string, Job] => [`${file}:${id}`, job]),
  );
}

describe("master CI builds and tests release", () => {
  test("the build gate exposes the profile it decided", () => {
    // Given
    const gate = workflow("build-gate.yml");
    const call = gate.on.workflow_call as { outputs: Record<string, { value: string }> };

    // Then
    expect(call.outputs.profile?.value ?? "").toContain("jobs.decide.outputs.profile");
    expect(JSON.stringify(gate.jobs.decide)).toContain("scripts/ci-profile.sh");
  });

  test("the gate appends the profile script's own output line, not a re-prefixed value", () => {
    // Given
    const decide = stepNamed(workflow("build-gate.yml").jobs.decide, "Decide")?.run ?? "";

    // When — ci-profile.sh already prints `profile=<value>`, ready for $GITHUB_OUTPUT.

    // Then — re-emitting it (`echo "profile=$profile"`) would double the prefix, and every
    // `target/${{ … }}` consumer would join `target/profile=debug`.
    expect(decide).toContain("bash scripts/ci-profile.sh");
    expect(decide).not.toContain('echo "profile=$profile"');
  });

  test("every job that compiles Rust reads the gate's profile", () => {
    // When
    const blind = rustJobs()
      .filter(([, job]) => !JSON.stringify(job).includes(PROFILE))
      .map(([id]) => id);

    // Then
    expect(rustJobs().length).toBeGreaterThan(0);
    expect(blind).toEqual([]);
  });

  test("every job that reads the gate's profile waits on the gate", () => {
    // Given — a `needs.gate` reference in a job that does not declare gate in needs evaluates to
    // the EMPTY string, not an error: the fixture binaries land in `target/` and every suite that
    // execs one fails. (First seen live: `Rust e2e shard`, whose needs listed only the build jobs.)
    const files = ["build-gate.yml", "ci.yml", "web.yml"];

    // When
    const blind = files.flatMap((file) =>
      Object.entries(workflow(file).jobs)
        .filter(([id, job]) => id !== "gate" && JSON.stringify(job).includes(PROFILE))
        .filter(([, job]) => {
          const needs = job.needs === undefined ? [] : Array.isArray(job.needs) ? job.needs : [job.needs];
          return !needs.includes("gate");
        })
        .map(([id]) => `${file}:${id}`),
    );

    // Then
    expect(blind).toEqual([]);
  });

  test("no release-profile job restores or saves a cargo cache except the cache feed", () => {
    // When
    const cachingOnRelease = rustJobs()
      .filter(([, job]) => rustCacheSteps(job).some((step) => !(step.if ?? "").includes(DEBUG_ONLY)))
      .map(([id]) => id);

    // Then
    expect(cachingOnRelease).toEqual([]);
  });

  test("the cache feed runs only on release runs and writes the keys pull requests restore", () => {
    // Given
    const feeds = Object.values(workflow("ci.yml").jobs).filter(isCacheFeed);

    // When
    const keys = feeds.flatMap((job) => rustCacheSteps(job).map((step) => String(step.with?.["shared-key"]))).sort();
    const testFeed = feeds.find((job) => JSON.stringify(job).includes("test-shard-"));

    // Then
    expect(keys).toEqual(["build", "build-arm64", "test-shard-${{ matrix.shard }}"]);
    expect(feeds.map((job) => job.if ?? "").every((condition) => condition.includes(RELEASE_ONLY))).toBe(true);
    expect(feeds.flatMap(rustCacheSteps).every((step) => step.with?.["save-if"] === undefined || step.with?.["save-if"] === true)).toBe(true);
    expect(testFeed?.strategy?.matrix?.shard).toEqual([1, 2, 3]);
    expect(JSON.stringify(testFeed)).toContain("--no-run");
  });

  test("both architectures upload their release set for one day under the names the publisher reads", () => {
    // Given
    const jobs = workflow("ci.yml").jobs;

    // When
    const releaseUploads = (id: string) =>
      uploadsOf(jobs[id])
        .filter((step) => String(step.with?.name).startsWith("tddy-release-"))
        .map((step) => ({ name: step.with?.name, retention: step.with?.["retention-days"], releaseOnly: (step.if ?? "").includes(RELEASE_ONLY) }));

    // Then
    expect(releaseUploads("rust-build")).toEqual([{ name: "tddy-release-x86_64-unknown-linux-gnu", retention: 1, releaseOnly: true }]);
    expect(releaseUploads("rust-build-arm64")).toEqual([{ name: "tddy-release-aarch64-unknown-linux-gnu", retention: 1, releaseOnly: true }]);
    expect(JSON.stringify(jobs["rust-build"])).toContain("scripts/stage-release-set.sh");
    expect(JSON.stringify(jobs["rust-build-arm64"])).toContain("scripts/stage-release-set.sh");
  });

  test("release test runs take their fixture binaries from target/release", () => {
    // Given
    const jobs = workflow("ci.yml").jobs;

    // When
    const fixtureInstalls = ["rust-test-shard", "rust-e2e-shard"].map((id) =>
      (jobs[id].steps ?? []).filter((step) => (step.name ?? "").startsWith("Install fixture binaries")).map((step) => step.run ?? ""),
    );

    // Then
    for (const runs of fixtureInstalls) {
      expect(runs.length).toBe(1);
      expect(runs[0]).toContain(`target/\${{ ${PROFILE} }}`);
      expect(runs[0]).not.toContain("target/debug");
    }
  });

  test("the web shards build their Rust fixtures in the gate's profile and point the tests at them", () => {
    // Given
    const shards = workflow("web.yml").jobs.tests;

    // When
    const coder = stepNamed(shards, "Build tddy-coder")?.run ?? "";
    const echo = stepNamed(shards, "Build the echo_server fixture")?.run ?? "";
    const binDir = shards.env?.TDDY_WORKSPACE_BIN_DIR ?? "";

    // Then
    expect(coder).toContain(PROFILE);
    expect(echo).toContain(PROFILE);
    expect(binDir).toContain(`target/\${{ ${PROFILE} }}`);
  });

  test("the new CI scripts' tests run in the Generated code check", () => {
    // Given
    const scriptTests = stepNamed(workflow("ci.yml").jobs["generated-code"], "CI script tests")?.run ?? "";

    // Then
    expect(scriptTests).toContain("./scripts/ci-profile.test.ts");
    expect(scriptTests).toContain("./scripts/stage-release-set.test.ts");
    expect(scriptTests).toContain("./scripts/master-release-ci.test.ts");
  });
});
