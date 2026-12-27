import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { PLATFORMS } from "./snapshot-release";

/**
 * The workflows around the rolling `snapshot` pre-release, read as data (Bun.YAML):
 *
 * - ci.yml packages each platform's release set on release runs (portability check, smoke-run on stock
 *   Ubuntu, tarball, .deb) as `Snapshot package (<triple>)` — part of the gate a snapshot needs;
 * - web.yml's `Web build` hands its bundle on, on release runs;
 * - snapshot.yml publishes once CI or Web completes on master, after the decision script agrees.
 *
 * snapshot.yml runs on `workflow_run`, so GitHub always runs master's copy and a pull request can
 * never exercise it — these structural pins and `snapshot-release.test.ts` are what review it.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-publish.md (#snapshot 3/4)
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
type Job = { name?: string; if?: string; "runs-on"?: string; permissions?: Record<string, string>; steps?: Step[] };
type Workflow = {
  on: Record<string, unknown>;
  permissions?: Record<string, string>;
  concurrency?: { group?: string; "cancel-in-progress"?: boolean };
  jobs: Record<string, Job>;
};

const ROOT = join(import.meta.dir, "..");
const WORKFLOWS = join(ROOT, ".github", "workflows");
const workflow = (file: string): Workflow =>
  existsSync(join(WORKFLOWS, file)) ? (Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow) : { on: {}, jobs: {} };

const RELEASE_ONLY = "needs.gate.outputs.profile == 'release'";
const text = (value: unknown) => JSON.stringify(value ?? "");
const uploadsOf = (job: Job) => (job.steps ?? []).filter((step) => (step.uses ?? "").startsWith("actions/upload-artifact"));
const packagingJob = (triple: string) => Object.values(workflow("ci.yml").jobs).find((job) => job.name === `Snapshot package (${triple})`);

describe("snapshot publisher workflow", () => {
  test("the publisher runs only after CI, Web or Bazel completes on master, or by hand", () => {
    // Given
    const triggers = workflow("snapshot.yml").on;

    // Then
    expect(Object.keys(triggers).sort()).toEqual(["workflow_dispatch", "workflow_run"]);
    expect(triggers.workflow_run).toEqual({ workflows: ["CI", "Web", "Bazel"], types: ["completed"], branches: ["master"] });
  });

  test("the publisher is serialised and never cancels a publish in flight", () => {
    // Given
    const concurrency = workflow("snapshot.yml").concurrency;

    // Then
    expect(concurrency?.group).toBe("snapshot-release");
    expect(concurrency?.["cancel-in-progress"]).toBe(false);
  });

  test("only the publish job may write contents", () => {
    // Given
    const snapshot = workflow("snapshot.yml");

    // When
    const writers = Object.entries(snapshot.jobs)
      .filter(([, job]) => job.permissions?.contents === "write")
      .map(([id]) => id);

    // Then
    expect(snapshot.permissions).toEqual({ contents: "read" });
    expect(writers).toEqual(["publish"]);
    expect(snapshot.jobs.publish?.permissions).toEqual({ contents: "write", actions: "read", checks: "read" });
  });

  test("the publish job refuses forks and non-push runs before it does anything", () => {
    // Given
    const condition = workflow("snapshot.yml").jobs.publish?.if ?? "";

    // Then
    expect(condition).toContain("github.repository == 'uppin/tddy-coder'");
    expect(condition).toContain("github.event.workflow_run.event == 'push'");
    expect(condition).toContain("github.event.workflow_run.head_repository.full_name == github.repository");
  });

  test("the publish job asks the decision script before touching the release", () => {
    // Given
    const steps = (workflow("snapshot.yml").jobs.publish?.steps ?? []).map((step) => step.run ?? "");

    // When
    const decide = steps.findIndex((run) => run.includes("scripts/snapshot-release.ts decide"));
    const firstRelease = steps.findIndex((run) => /gh release (create|upload|edit|delete-asset)/.test(run));

    // Then
    expect(decide).toBeGreaterThanOrEqual(0);
    expect(firstRelease).toBeGreaterThan(decide);
  });
});

describe("snapshot packaging", () => {
  test("each platform has a packaging job on release runs that smoke-runs the binaries on Ubuntu 22.04 and 24.04", () => {
    for (const { triple } of PLATFORMS) {
      // When
      const job = packagingJob(triple);

      // Then
      expect(job?.if ?? "").toContain(RELEASE_ONLY);
      expect(text(job)).toContain(`tddy-release-${triple}`);
      expect(text(job)).toContain("scripts/check-portable-binary.sh");
      expect(text(job)).toContain("ubuntu:22.04");
      expect(text(job)).toContain("ubuntu:24.04");
      expect(text(job)).toContain("scripts/package-deb.sh");
    }
  });

  test("packaging uploads one artifact per platform for one day", () => {
    for (const { triple } of PLATFORMS) {
      // When
      const uploads = uploadsOf(packagingJob(triple) ?? {}).map((step) => ({ name: step.with?.name, retention: step.with?.["retention-days"] }));

      // Then
      expect(uploads).toEqual([{ name: `tddy-snapshot-${triple}`, retention: 1 }]);
    }
  });

  test("the web build hands its bundle on for release runs", () => {
    // When
    const uploads = uploadsOf(workflow("web.yml").jobs.build).map((step) => ({
      name: step.with?.name,
      path: step.with?.path,
      retention: step.with?.["retention-days"],
      releaseOnly: (step.if ?? "").includes(RELEASE_ONLY),
    }));

    // Then
    expect(uploads).toEqual([{ name: "tddy-web-dist", path: "packages/tddy-web/dist", retention: 1, releaseOnly: true }]);
  });

  test("publish.sh builds its deb through the shared packaging script", () => {
    // Given
    const publish = readFileSync(join(ROOT, "publish.sh"), "utf8");

    // Then
    expect(publish).toContain("scripts/package-deb.sh");
    expect(publish).not.toContain("dpkg-deb --root-owner-group --build");
  });

  test("the snapshot scripts' tests run in the Generated code check", () => {
    // Given
    const scriptTests = (workflow("ci.yml").jobs["generated-code"]?.steps ?? []).find((step) => step.name === "CI script tests")?.run ?? "";

    // Then
    expect(scriptTests).toContain("./scripts/snapshot-release.test.ts");
    expect(scriptTests).toContain("./scripts/snapshot-workflow.test.ts");
    expect(scriptTests).toContain("./scripts/package-deb.test.ts");
  });
});
