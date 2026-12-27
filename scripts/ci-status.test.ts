import { describe, expect, test } from "bun:test";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `scripts/ci-status.sh` reads the Bazel shards' counts and failing tests from the artifacts the
 * pull_request run of bazel.yml left, since the shards publish no check run of their own. These
 * tests run the script with a `gh` of their own on `PATH`.
 */

const SCRIPT = join(import.meta.dir, "ci-status.sh");

/**
 * Runs the script for PR 7, whose head carries the pull_request Bazel run `run` (and, when a
 * `dispatch` run number is given, a dispatched run the PR does not list) with these shard reports.
 */
function ciStatus(
  args: string[],
  { run = "20", dispatch, reports = {} }: { run?: string; dispatch?: string; reports?: Record<number, string> } = {},
) {
  const bin = mkdtempSync(join(tmpdir(), "ci-status-"));
  for (const [shard, report] of Object.entries(reports)) writeFileSync(join(bin, `report-${shard}`), report);
  const dispatches = dispatch
    ? `
  *runs?head_sha*) echo '${dispatch}' ;;
  "run download ${dispatch}"*) exit 1 ;;`
    : "";
  const gh = join(bin, "gh");
  writeFileSync(
    gh,
    `#!/usr/bin/env bash
case "$*" in
  "repo view"*) echo o/r ;;
  *headRefOid*) echo 41578458ca320b12d49b3e735748efcd15f5cc95 ;;
  *title*) echo "a title" ;;
  *isDraft*) echo false ;;
  *runs?event=pull_request*head_sha*) echo '${run}' ;;
  "run download ${run} "*"bazel-report-*"*)
    into="\${@: -1}"
    for report in '${bin}'/report-*; do
      [ -f "$report" ] || exit 1
      shard="\${report##*-}"
      mkdir -p "$into/bazel-report-$shard" && cp "$report" "$into/bazel-report-$shard/shard-$shard.txt"
    done ;;${dispatches}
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
    const report = ciStatus([], { reports: { 1: "5 tests run, 5 passed, 0 failed, 0 skipped\n", 2: RED } });

    expect(report).toContain("Rust tests shard 1: 5 tests run, 5 passed, 0 failed, 0 skipped");
    expect(report).toContain("Rust tests shard 2: 3 tests run, 2 passed, 1 failed, 0 skipped");
    expect(report).not.toContain("✗");
  });

  test("reads the pull_request run of the head, not a dispatched one the PR does not list", () => {
    // Given a head whose newest Bazel run is a #forcebuild dispatch, and a pull_request run before it
    const report = ciStatus([], { run: "20", dispatch: "999", reports: { 1: "5 tests run, 5 passed, 0 failed, 0 skipped\n" } });

    // Then the counts come from the pull_request run's artifacts
    expect(report).toContain("Rust tests shard 1: 5 tests run, 5 passed, 0 failed, 0 skipped");
    expect(report).not.toContain("999");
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
