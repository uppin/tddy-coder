import { describe, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PLATFORMS } from "./snapshot-release";

/**
 * The workflows around the rolling `snapshot` pre-release, read as data (Bun.YAML):
 *
 * - release-e2e.yml packages each platform's release set on release runs (portability check, smoke-run on stock
 *   Ubuntu, tarball, .deb) as `Snapshot package (<triple>)` — part of the gate a snapshot needs;
 * - snapshot.yml publishes once CI, Bazel and that workflow completed on master, after the decision script agrees.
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
const packagingJob = (triple: string) => Object.values(workflow("release-e2e.yml").jobs).find((job) => job.name === `Snapshot package (${triple})`);

describe("snapshot publisher workflow", () => {
  test("the publisher runs only after CI, Bazel or the release build completes on master, or by hand", () => {
    // Given
    const triggers = workflow("snapshot.yml").on;

    // Then
    expect(Object.keys(triggers).sort()).toEqual(["workflow_dispatch", "workflow_run"]);
    expect(triggers.workflow_run).toEqual({ workflows: ["CI", "Bazel", "Release and e2e"], types: ["completed"], branches: ["master"] });
  });

  test("the publisher is serialised and never cancels a publish in flight", () => {
    // Given
    const concurrency = workflow("snapshot.yml").concurrency;

    // Then
    expect(concurrency?.group).toBe("snapshot-release");
    expect(concurrency?.["cancel-in-progress"]).toBe(false);
  });

  test("names the release run of the commit while that run is still going, because the decision comes a minute later", () => {
    // Given a `gh` that knows one release run of the commit, not finished yet: it lists nothing for `--status success`
    const directory = mkdtempSync(join(tmpdir(), "snapshot-run-"));
    try {
      const gh = join(directory, "gh");
      writeFileSync(gh, '#!/bin/sh\ncase " $* " in *" --status success "*) ;; *" --commit abc123 "*) echo 4711 ;; esac\n');
      chmodSync(gh, 0o755);
      const step = (workflow("snapshot.yml").jobs.publish?.steps ?? []).find((each) => each.name === "Resolve the release run to publish");
      const script = (step?.run ?? "").replaceAll("${{ github.event.workflow_run.head_sha }}", "abc123");
      const output = join(directory, "output");
      writeFileSync(output, "");

      // When
      const run = Bun.spawnSync(["bash", "-c", script], {
        env: { PATH: `${directory}:${process.env.PATH}`, EVENT_NAME: "workflow_run", GITHUB_OUTPUT: output },
      });

      // Then
      expect(run.exitCode).toBe(0);
      expect(readFileSync(output, "utf8")).toBe("run_id=4711\nsha=abc123\n");
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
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

  test("a push to master publishes: no part of the condition is switched off", () => {
    expect(workflow("snapshot.yml").jobs.publish?.if).not.toMatch(/\bfalse\b/);
  });

  test("every asset comes from the release run of the commit it publishes", () => {
    // Given
    const steps = workflow("snapshot.yml").jobs.publish?.steps ?? [];

    // When
    const resolve = steps.find((step) => step.name === "Resolve the release run to publish")?.run ?? "";
    const downloads = steps.filter((step) => step.uses?.startsWith("actions/download-artifact"));

    // Then: the run that finished last can be another workflow's
    expect(resolve).toMatch(/gh run list --workflow release-e2e\.yml .*--commit "\$sha"/s);
    expect(resolve).not.toContain('run_id="${{ github.event.workflow_run.id }}"');
    expect(downloads.map((step) => step.with?.pattern ?? step.with?.name)).toEqual(["tddy-snapshot-*", "tddy-desktop-snapshot-*", "tddy-web-dist"]);
    expect(new Set(downloads.map((step) => step.with?.["run-id"]))).toEqual(new Set(["${{ steps.release-run.outputs.run_id }}"]));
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
