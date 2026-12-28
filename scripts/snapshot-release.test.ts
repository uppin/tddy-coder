import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  type CheckRun,
  PLATFORMS,
  type PublishInput,
  REQUIRED_CHECKS,
  SNAPSHOT_CHECKS,
  debVersion,
  publishDecision,
  renderReleaseNotes,
  sha256sums,
  snapshotAssetNames,
  staleAssets,
} from "./snapshot-release";

/**
 * The snapshot publisher's decisions. `snapshot.yml` cannot run from a pull request (`workflow_run`
 * is always master's copy), so this is where its behaviour is specified.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-publish.md (#snapshot 3/4)
 */

const SHA = "833f543a1c0ffee0000000000000000000000000";
const OLDER_SHA = "3932a5743c0ffee0000000000000000000000000";

const succeeded = (name: string): CheckRun => ({ name, status: "completed", conclusion: "success" });
const everyCheckGreen = (): CheckRun[] => [...REQUIRED_CHECKS, ...SNAPSHOT_CHECKS].map(succeeded);

function aMasterPush(overrides: Partial<PublishInput> = {}): PublishInput {
  return {
    event: "push",
    headBranch: "master",
    headRepository: "uppin/tddy-coder",
    repository: "uppin/tddy-coder",
    sha: SHA,
    checkRuns: everyCheckGreen(),
    currentSnapshotSha: OLDER_SHA,
    currentIsAncestor: true,
    ...overrides,
  };
}

const replacing = (runs: CheckRun[], name: string, replacement: CheckRun) =>
  runs.map((run) => (run.name === name ? replacement : run));

/** The `required_status_checks` contexts in the ruleset JSON that docs/dev/guides/ci.md documents. */
function rulesetRequiredContexts(): string[] {
  const guide = readFileSync(join(import.meta.dir, "..", "docs", "dev", "guides", "ci.md"), "utf8");
  const json = guide.match(/<<'JSON'\n([\s\S]*?)\nJSON/)?.[1] ?? "{}";
  const ruleset = JSON.parse(json) as { rules?: { parameters?: { required_status_checks?: { context: string }[] } }[] };
  return (ruleset.rules ?? []).flatMap((rule) => rule.parameters?.required_status_checks ?? []).map((check) => check.context);
}

describe("snapshot assets", () => {
  test("names one tarball and one deb per platform, the web tarball and the checksums", () => {
    // When
    const names = snapshotAssetNames(PLATFORMS);

    // Then
    expect(names).toEqual([
      "tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz",
      "tddy-snapshot-amd64.deb",
      "tddy-snapshot-aarch64-unknown-linux-gnu.tar.gz",
      "tddy-snapshot-arm64.deb",
      "tddy-web-snapshot.tar.gz",
      "SHA256SUMS",
    ]);
  });

  test("asset names never contain the commit", () => {
    // When
    const names = snapshotAssetNames(PLATFORMS);

    // Then
    expect(names.filter((name) => name.includes(SHA.slice(0, 7)))).toEqual([]);
  });

  test("the deb version orders snapshots by build time and names the commit", () => {
    // When
    const version = debVersion("0.1.0", new Date("2026-12-04T01:30:00Z"), SHA);

    // Then
    expect(version).toBe("0.1.0~snapshot.202612040130.833f543");
  });

  test("assets the new snapshot no longer produces are deleted", () => {
    // Given
    const existing = ["tddy-snapshot-amd64.deb", "tddy-snapshot-riscv64.deb", "SHA256SUMS"];

    // When
    const stale = staleAssets(existing, snapshotAssetNames(PLATFORMS));

    // Then
    expect(stale).toEqual(["tddy-snapshot-riscv64.deb"]);
  });
});

describe("publish decision", () => {
  test("publishes a push to master whose required and packaging checks all succeeded", () => {
    // When
    const decision = publishDecision(aMasterPush());

    // Then
    expect(decision).toEqual({ publish: true });
  });

  test("does not publish a pull request", () => {
    // When
    const decision = publishDecision(aMasterPush({ event: "pull_request" }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "not a push: pull_request" });
  });

  test("does not publish from a fork", () => {
    // When
    const decision = publishDecision(aMasterPush({ headRepository: "someone/tddy-coder" }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "head is from someone/tddy-coder, not uppin/tddy-coder" });
  });

  test("does not publish another branch", () => {
    // When
    const decision = publishDecision(aMasterPush({ headBranch: "feature/snapshot/publish" }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "not master: feature/snapshot/publish" });
  });

  test("does not publish while a required check is still running", () => {
    // Given
    const runs = replacing(everyCheckGreen(), "Generated code", { name: "Generated code", status: "in_progress", conclusion: null });

    // When
    const decision = publishDecision(aMasterPush({ checkRuns: runs }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "not finished: Generated code" });
  });

  test("does not publish when a required check failed", () => {
    // Given
    const runs = replacing(everyCheckGreen(), "Rust tests", { name: "Rust tests", status: "completed", conclusion: "failure" });

    // When
    const decision = publishDecision(aMasterPush({ checkRuns: runs }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "not green: Rust tests (failure)" });
  });

  test("does not publish when a packaging check is missing", () => {
    // Given
    const runs = everyCheckGreen().filter((run) => run.name !== "Snapshot package (aarch64-unknown-linux-gnu)");

    // When
    const decision = publishDecision(aMasterPush({ checkRuns: runs }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "missing: Snapshot package (aarch64-unknown-linux-gnu)" });
  });

  test("does not publish binaries whose own check failed", () => {
    // Given
    const runs = replacing(everyCheckGreen(), "Release build", { name: "Release build", status: "completed", conclusion: "failure" });

    // When
    const decision = publishDecision(aMasterPush({ checkRuns: runs }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "not green: Release build (failure)" });
  });

  test("does not move the snapshot back to an older commit", () => {
    // When
    const decision = publishDecision(aMasterPush({ currentSnapshotSha: "f00dfeed0000000000000000000000000000beef", currentIsAncestor: false }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "snapshot is at f00dfee, which is not an ancestor of 833f543" });
  });

  test("does not republish the commit it already points at", () => {
    // When
    const decision = publishDecision(aMasterPush({ currentSnapshotSha: SHA, currentIsAncestor: true }));

    // Then
    expect(decision).toEqual({ publish: false, reason: "snapshot already at 833f543" });
  });

  test("the required checks are the ruleset's required contexts", () => {
    // When
    const documented = rulesetRequiredContexts();

    // Then
    expect(documented.length).toBeGreaterThan(0);
    expect([...REQUIRED_CHECKS].sort()).toEqual([...documented].sort());
    expect(SNAPSHOT_CHECKS).toEqual(expect.arrayContaining(PLATFORMS.map(({ triple }) => `Snapshot package (${triple})`)));
  });
});

describe("release text", () => {
  test("checksums are listed one per line as sha256sum prints them", () => {
    // When
    const sums = sha256sums([
      { name: "tddy-snapshot-amd64.deb", sha256: "a".repeat(64) },
      { name: "tddy-web-snapshot.tar.gz", sha256: "b".repeat(64) },
    ]);

    // Then
    expect(sums).toBe(`${"a".repeat(64)}  tddy-snapshot-amd64.deb\n${"b".repeat(64)}  tddy-web-snapshot.tar.gz\n`);
  });

  test("release notes name the commit, the build time, the glibc floor and every checksum", () => {
    // When
    const notes = renderReleaseNotes({
      sha: SHA,
      builtAt: new Date("2026-12-04T01:30:00Z"),
      glibcFloor: "2.35",
      runUrl: "https://github.com/uppin/tddy-coder/actions/runs/1",
      checksums: [
        { name: "tddy-snapshot-amd64.deb", sha256: "a".repeat(64) },
        { name: "tddy-web-snapshot.tar.gz", sha256: "b".repeat(64) },
      ],
    });

    // Then
    expect(notes).toContain(SHA);
    expect(notes).toContain("2026-12-04T01:30:00Z");
    expect(notes).toContain(
      "glibc floor of the command-line binaries: glibc 2.35 — each smoke-ran on stock Ubuntu 22.04 and 24.04",
    );
    expect(notes).toContain("the desktop bundles need Ubuntu 22.04's glibc 2.35");
    expect(notes).toContain("https://github.com/uppin/tddy-coder/actions/runs/1");
    expect(notes).toContain(`${"a".repeat(64)}  tddy-snapshot-amd64.deb`);
    expect(notes).toContain(`${"b".repeat(64)}  tddy-web-snapshot.tar.gz`);
  });
});
