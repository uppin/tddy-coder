import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { join } from "node:path";

/**
 * The build gate decides the cargo profile once for the whole run: release on master, debug
 * everywhere else. Every Rust job of ci.yml and web.yml reads that one answer.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-master-release-ci.md (#snapshot 2/4)
 */

const SCRIPT = join(import.meta.dir, "ci-profile.sh");

function profileFor(event: string, ref: string) {
  const run = spawnSync("bash", [SCRIPT], { env: { PATH: process.env.PATH, EVENT: event, REF: ref }, encoding: "utf8" });
  return { status: run.status, output: run.stdout.trim() };
}

describe("ci-profile.sh", () => {
  test("a push to master builds release", () => {
    // When
    const decided = profileFor("push", "refs/heads/master");

    // Then
    expect(decided).toEqual({ status: 0, output: "profile=release" });
  });

  test("a manual dispatch on master builds release", () => {
    // When
    const decided = profileFor("workflow_dispatch", "refs/heads/master");

    // Then
    expect(decided).toEqual({ status: 0, output: "profile=release" });
  });

  test("a pull request builds debug", () => {
    // When
    const decided = profileFor("pull_request", "refs/pull/1113/merge");

    // Then
    expect(decided).toEqual({ status: 0, output: "profile=debug" });
  });

  test("a #forcebuild dispatch on a PR branch builds debug", () => {
    // When
    const decided = profileFor("workflow_dispatch", "refs/heads/feature/snapshot/publish");

    // Then
    expect(decided).toEqual({ status: 0, output: "profile=debug" });
  });

  test("a push to any other branch builds debug", () => {
    // When
    const decided = profileFor("push", "refs/heads/master-backup");

    // Then
    expect(decided).toEqual({ status: 0, output: "profile=debug" });
  });
});
