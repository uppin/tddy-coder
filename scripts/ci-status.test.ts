import { describe, expect, test } from "bun:test";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `scripts/ci-status.sh` reads the Bazel shards' counts and failing tests from the artifacts their run
 * left, since the shards publish no check run. These tests run the script with a `gh` of their own on
 * `PATH`.
 */

const SCRIPT = join(import.meta.dir, "ci-status.sh");

/** Runs the script for PR 7, whose head has the Bazel run `run` with these shard reports. */
function ciStatus(args: string[], { run = "20", reports = {} }: { run?: string; reports?: Record<number, string> }) {
  const bin = mkdtempSync(join(tmpdir(), "ci-status-"));
  for (const [shard, report] of Object.entries(reports)) writeFileSync(join(bin, `report-${shard}`), report);
  const gh = join(bin, "gh");
  writeFileSync(
    gh,
    `#!/usr/bin/env bash
case "$*" in
  "repo view"*) echo o/r ;;
  *headRefOid*) echo 41578458ca320b12d49b3e735748efcd15f5cc95 ;;
  *title*) echo "a title" ;;
  *isDraft*) echo false ;;
  *actions/workflows/bazel.yml/runs*) echo '${run}' ;;
  "run download ${run} "*"bazel-report-*"*)
    into="\${@: -1}"
    for report in '${bin}'/report-*; do
      [ -f "$report" ] || exit 1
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
  test("prints each shard's counts", () => {
    const report = ciStatus([], { reports: { 1: "5 tests run, 5 passed, 0 failed, 0 skipped\n", 2: RED } });

    expect(report).toContain("Bazel tests shard 1: 5 tests run, 5 passed, 0 failed, 0 skipped");
    expect(report).toContain("Bazel tests shard 2: 3 tests run, 2 passed, 1 failed, 0 skipped");
    expect(report).not.toContain("✗");
  });

  test("with --failures, names each failing test and why", () => {
    const report = ciStatus(["--failures"], { reports: { 2: RED } });

    expect(report).toContain("✗ //a:one adds\n    one is not two");
  });

  test("says so when the Bazel run has left no report yet", () => {
    expect(ciStatus([], {})).toContain("Bazel run 20: no shard report");
  });

  test("says nothing of Bazel on a commit it did not run on", () => {
    expect(ciStatus([], { run: "" })).not.toContain("Bazel");
  });
});
