import { describe, expect, test } from "bun:test";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `scripts/ci-status.sh` reads the Bazel shards' counts and failing tests from the artifacts a
 * bazel.yml run on the head left, since the shards publish no check run of their own. These tests
 * run the script with a `gh` of their own on `PATH`, which answers `--jq` with the real `jq`.
 */

const SCRIPT = join(import.meta.dir, "ci-status.sh");

type Run = { id: number; event: "pull_request" | "workflow_dispatch"; reports?: Record<number, string>; hostTools?: string; livekit?: string };

/** Runs the script for PR 7, whose head has these Bazel runs, newest first. */
function ciStatus(args: string[], runs: Run[]) {
  const bin = mkdtempSync(join(tmpdir(), "ci-status-"));
  writeFileSync(join(bin, "runs.json"), JSON.stringify({ workflow_runs: runs.map(({ id, event }) => ({ id, event })) }));
  for (const { id, reports = {}, hostTools, livekit } of runs) {
    if (livekit) writeFileSync(join(bin, `livekit-${id}`), livekit);
    if (hostTools) writeFileSync(join(bin, `host-${id}`), hostTools);
    for (const [shard, report] of Object.entries(reports)) writeFileSync(join(bin, `report-${id}-${shard}`), report);
  }
  const gh = join(bin, "gh");
  writeFileSync(
    gh,
    `#!/usr/bin/env bash
case "$*" in
  "repo view"*) echo o/r ;;
  *headRefOid*) echo 41578458ca320b12d49b3e735748efcd15f5cc95 ;;
  *title*) echo "a title" ;;
  *isDraft*) echo false ;;
  *bazel.yml/runs?head_sha=*) jq -r "\${@: -1}" '${bin}/runs.json' ;;
  "run download "*"bazel-report-*"*)
    into="\${@: -1}"
    found=1
    if [ -f '${bin}'/host-"$3" ]; then
      mkdir -p "$into/bazel-report-host-tools" && cp '${bin}'/host-"$3" "$into/bazel-report-host-tools/host-tools.txt"
      found=0
    fi
    if [ -f '${bin}'/livekit-"$3" ]; then
      mkdir -p "$into/bazel-report-livekit" && cp '${bin}'/livekit-"$3" "$into/bazel-report-livekit/livekit.txt"
      found=0
    fi
    for report in '${bin}'/report-"$3"-*; do
      [ -f "$report" ] || exit "$found"
      shard="\${report##*-}"
      mkdir -p "$into/bazel-report-$shard" && cp "$report" "$into/bazel-report-$shard/shard-$shard.txt"
    done ;;
esac
`,
  );
  chmodSync(gh, 0o755);
  const { exitCode, stdout } = Bun.spawnSync(["bash", SCRIPT, "7", ...args], {
    env: { PATH: `${bin}:${process.env.PATH ?? ""}`, TMPDIR: tmpdir() },
  });
  expect(exitCode).toBe(0);
  return stdout.toString();
}

const RED = "3 tests run, 2 passed, 1 failed, 0 skipped\n✗ //a:one adds\n    one is not two\n";

describe("ci-status.sh and the Bazel shards", () => {
  test("prints each shard's counts under the check name Rust tests", () => {
    const report = ciStatus([], [{ id: 20, event: "pull_request", reports: { 1: "5 tests run, 5 passed, 0 failed, 0 skipped\n", 2: RED } }]);

    expect(report).toContain("Rust tests shard 1: 5 tests run, 5 passed, 0 failed, 0 skipped");
    expect(report).toContain("Rust tests shard 2: 3 tests run, 2 passed, 1 failed, 0 skipped");
    expect(report).not.toContain("✗");
  });

  test("reads the pull request's own run before a newer dispatched one", () => {
    // When
    const report = ciStatus([], [
      { id: 999, event: "workflow_dispatch", reports: { 1: RED } },
      { id: 20, event: "pull_request", reports: { 1: "5 tests run, 5 passed, 0 failed, 0 skipped\n" } },
    ]);

    // Then
    expect(report).toContain("Rust tests shard 1: 5 tests run, 5 passed, 0 failed, 0 skipped");
    expect(report).not.toContain("3 tests run");
  });

  test("reads the run #forcebuild dispatched when the pull request's own built nothing, as on a draft", () => {
    // When
    const report = ciStatus([], [
      { id: 999, event: "workflow_dispatch", reports: { 1: RED } },
      { id: 20, event: "pull_request" },
    ]);

    // Then
    expect(report).toContain("Rust tests shard 1: 3 tests run, 2 passed, 1 failed, 0 skipped");
  });

  test("with --failures, names each failing test and why", () => {
    const report = ciStatus(["--failures"], [{ id: 20, event: "pull_request", reports: { 2: RED } }]);

    expect(report).toContain("✗ //a:one adds\n    one is not two");
  });

  test("prints the counts of the tests with host tools under their own name, and their failures", () => {
    // When
    const report = ciStatus(["--failures"], [{ id: 20, event: "pull_request", hostTools: RED }]);

    // Then
    expect(report).toContain("Rust tests with host tools: 3 tests run, 2 passed, 1 failed, 0 skipped");
    expect(report).toContain("✗ //a:one adds\n    one is not two");
    expect(report).not.toContain("no shard report");
  });

  test("prints the counts of the LiveKit tests under the name of their check, and their failures", () => {
    // When
    const report = ciStatus(["--failures"], [{ id: 20, event: "pull_request", livekit: RED }]);

    // Then
    expect(report).toContain("Rust LiveKit e2e tests: 3 tests run, 2 passed, 1 failed, 0 skipped");
    expect(report).toContain("✗ //a:one adds\n    one is not two");
    expect(report).not.toContain("no shard report");
  });

  test("says so when the Bazel run has left no report yet", () => {
    expect(ciStatus([], [{ id: 20, event: "pull_request" }])).toContain("Bazel run 20: no shard report");
  });

  test("says nothing of Bazel on a commit it did not run on", () => {
    expect(ciStatus([], [])).not.toContain("Bazel");
  });
});
