import { describe, expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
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
 * platform, built by Bazel and `scripts/bundle-desktop.sh` on master's release runs as
 * `Snapshot desktop (<triple>)` checks, which the publisher requires like every other packaging
 * check.
 *
 * Plan: docs/dev/changesets/2026-12-04-snapshot-desktop-linux.md (#snapshot 4/4)
 */

type Step = { id?: string; name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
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
      // The app is built the way every other shipped binary is (bazel/binaries.tsv, set
      // `desktop`), and the bundles are wrapped from the built binary — the job compiles nothing
      // of its own and runs no tauri build.
      expect(text(job)).toContain("scripts/bazel-bins.sh");
      expect(text(job)).toMatch(/--bundles deb,appimage/);
      expect(text(job)).toContain("scripts/bundle-desktop.sh");
      // Bazel's hermetic Linux toolchain and the desktop sysroot bring clang, the WebKitGTK/GTK
      // development libraries and pkg-config for the build, so no Rust toolchain is installed and
      // none of the compile-time tools the old cargo build probed the host for (clang, cmake,
      // protoc, the app's own -dev packages). What stays is the WebKitGTK stack the AppImage
      // bundles: linuxdeploy walks the binary's shared libraries on the host.
      expect(text(job)).toContain("./.github/actions/bazel-setup");
      expect(text(job)).toContain("libwebkit2gtk-4.1-dev");
      expect(text(job)).toContain("pkg-config");
      expect(text(job)).not.toMatch(/dtolnay\/rust-toolchain|webrtc-prebuilt/);
      expect(text(job)).not.toMatch(/clang-21|protobuf|cmake|libxdo|libssl-dev|patchelf/);
    }
  });

  // A commit can have two Web runs: a pull request's own (debug, no bundle) and a dispatched release
  // run. Only the one started the way this CI run was started carries this run's bundle.
  test("a dispatched release run embeds the dispatched Web run's bundle, not the pull request's", () => {
    for (const { triple } of PLATFORMS) {
      // Given
      const dir = mkdtempSync(join(tmpdir(), "web-run-"));
      try {
        writeFileSync(
          join(dir, "gh"),
          `#!/bin/bash\ncase "$*" in *"run list"*"--event workflow_dispatch"*) echo 111 ;; *"run list"*) echo 222 ;; esac\n`,
          { mode: 0o755 },
        );
        const output = join(dir, "output");
        const step = desktopJob(triple)?.steps?.find((candidate) => candidate.id === "web-dist");

        // When
        const run = Bun.spawnSync(["bash", "-c", step?.run ?? "exit 1"], {
          env: { PATH: `${dir}:${process.env.PATH}`, GITHUB_SHA: SHA, GITHUB_EVENT_NAME: "workflow_dispatch", GITHUB_OUTPUT: output },
        });

        // Then
        expect(run.exitCode).toBe(0);
        expect(readFileSync(output, "utf8")).toBe("run_id=111\n");
      } finally {
        rmSync(dir, { recursive: true, force: true });
      }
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
