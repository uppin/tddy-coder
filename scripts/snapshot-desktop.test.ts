import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  type CheckRun,
  DESKTOP_CHECKS,
  PLATFORMS,
  type PublishInput,
  REQUIRED_CHECKS,
  SNAPSHOT_CHECKS,
  desktopAssetNames,
  publishDecision,
} from "./snapshot-release";

/**
 * The rolling `snapshot` pre-release carries the Linux desktop app: a `.deb` and an AppImage per
 * platform, built by `tauri build` on master's release runs as `Snapshot desktop (<triple>)` checks,
 * which the publisher requires like every other packaging check.
 *
 * Plan: docs/dev/changesets/2026-12-04-snapshot-desktop-linux.md (#snapshot 4/4)
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
type Job = { name?: string; if?: string; steps?: Step[] };
type Workflow = { jobs: Record<string, Job> };

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");
const workflow = (file: string) => Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow;
const text = (value: unknown) => JSON.stringify(value ?? "");
const desktopJob = (triple: string) => Object.values(workflow("ci.yml").jobs).find((job) => job.name === `Snapshot desktop (${triple})`);

const SHA = "833f543a1c0ffee0000000000000000000000000";
const succeeded = (name: string): CheckRun => ({ name, status: "completed", conclusion: "success" });

function aMasterPushWith(checkRuns: CheckRun[]): PublishInput {
  return {
    event: "push",
    headBranch: "master",
    headRepository: "uppin/tddy-coder",
    repository: "uppin/tddy-coder",
    sha: SHA,
    checkRuns,
    currentSnapshotSha: null,
    currentIsAncestor: false,
  };
}

describe("desktop snapshot assets", () => {
  test("names a desktop deb and AppImage per platform", () => {
    // When
    const names = desktopAssetNames(PLATFORMS);

    // Then
    expect(names).toEqual([
      "tddy-desktop-snapshot-amd64.deb",
      "tddy-desktop-snapshot-x86_64.AppImage",
      "tddy-desktop-snapshot-arm64.deb",
      "tddy-desktop-snapshot-aarch64.AppImage",
    ]);
  });

  test("desktop asset names never contain the commit", () => {
    // When
    const names = desktopAssetNames(PLATFORMS);

    // Then
    expect(names.filter((name) => name.includes(SHA.slice(0, 7)))).toEqual([]);
  });

  test("a snapshot needs every platform's desktop check", () => {
    // Then
    expect(DESKTOP_CHECKS).toEqual(PLATFORMS.map(({ triple }) => `Snapshot desktop (${triple})`));
    expect(SNAPSHOT_CHECKS).toEqual(expect.arrayContaining(DESKTOP_CHECKS));
  });

  test("does not publish while a desktop check is missing", () => {
    // Given
    const runs = [...REQUIRED_CHECKS, ...SNAPSHOT_CHECKS]
      .filter((name) => name !== "Snapshot desktop (aarch64-unknown-linux-gnu)")
      .map(succeeded);

    // When
    const decision = publishDecision(aMasterPushWith(runs));

    // Then
    expect(decision).toEqual({ publish: false, reason: "missing: Snapshot desktop (aarch64-unknown-linux-gnu)" });
  });
});

describe("desktop snapshot workflows", () => {
  test("each platform has a desktop job on release runs that builds the deb and AppImage bundles", () => {
    for (const { triple } of PLATFORMS) {
      // When
      const job = desktopJob(triple);

      // Then
      expect(job?.if ?? "").toContain("needs.gate.outputs.profile == 'release'");
      expect(text(job)).toContain("tddy-web-dist");
      expect(text(job)).toMatch(/--bundles deb,appimage/);
      // The job runs outside nix, so it must install every host tool the build
      // shells out to — a current protoc (prost/tonic build scripts; Ubuntu
      // 22.04's 3.12 rejects proto3 optional), pkg-config (webkit/soup sys
      // crates) and cmake (aws-lc-sys) included.
      expect(text(job)).toContain("Install a current protoc");
      expect(text(job)).toContain("pkg-config");
      expect(text(job)).toContain("cmake");
    }
  });

  test("desktop jobs upload one artifact per platform for one day", () => {
    for (const { triple } of PLATFORMS) {
      // When
      const uploads = (desktopJob(triple)?.steps ?? [])
        .filter((step) => (step.uses ?? "").startsWith("actions/upload-artifact"))
        .map((step) => ({ name: step.with?.name, retention: step.with?.["retention-days"] }));

      // Then
      expect(uploads).toEqual([{ name: `tddy-desktop-snapshot-${triple}`, retention: 1 }]);
    }
  });

  test("the publisher downloads the desktop artifacts", () => {
    // Given
    const publish = workflow("snapshot.yml").jobs.publish;

    // Then
    expect(text(publish)).toContain("tddy-desktop-snapshot-");
  });

  test("the desktop tests run in the Generated code check", () => {
    // Given
    const scriptTests = (workflow("ci.yml").jobs["generated-code"]?.steps ?? []).find((step) => step.name === "CI script tests")?.run ?? "";

    // Then
    expect(scriptTests).toContain("./scripts/snapshot-desktop.test.ts");
  });
});
