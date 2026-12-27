import { describe, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `scripts/wait-for-rust-build.sh` gets the binaries CI's `Rust build` made of a commit to the VM check
 * that deploys them. These tests run it with a `gh`, a `date` and a `sleep` of their own on `PATH`, so
 * an hour in the queue passes in seconds.
 */

const SCRIPT = join(import.meta.dir, "wait-for-rust-build.sh");
const WORKFLOW = join(import.meta.dir, "..", ".github", "workflows", "vm-tests.yml");
const SHA = "41578458ca320b12d49b3e735748efcd15f5cc95";
const MINUTE = 60;
const HOUR = 60 * MINUTE;

/** What the `Rust build` of one CI run is doing from `at` seconds on; no `build`: the run has no such job. */
type Moment = { at: number; run?: string; conclusion?: string; build?: { status: string; conclusion?: string } };

const queued = (at: number): Moment => ({ at, run: "in_progress", build: { status: "queued" } });
const building = (at: number): Moment => ({ at, run: "in_progress", build: { status: "in_progress" } });
const built = (at: number, conclusion: string): Moment => ({
  at,
  run: "in_progress",
  build: { status: "completed", conclusion },
});
const finishedWithoutABuild = (at: number): Moment => ({ at, run: "completed", conclusion: "success" });
const cancelled = (at: number): Moment => ({ at, run: "completed", conclusion: "cancelled" });

/** Answers `gh run list|view|download` from the moment the clock stands at. */
const fakeGh = (dir: string) => `
now=$(<'${dir}/clock')
option() { while [ $# -gt 1 ]; do [ "$1" = "$name" ] && { echo "$2"; return; }; shift; done; }
answer() { jq -c --argjson now "$now" "$1" '${dir}/runs.json' | jq -r "$2"; }
at='def at: map(select(.at <= $now)) | last;'
jq_option=$(name=--jq option "$@")
case "$1 $2" in
  "run list")
    [ "$(name=--commit option "$@")/$(name=--event option "$@")/$(name=--workflow option "$@")" = "${SHA}/pull_request/CI" ] || exit 3
    answer "$at"' to_entries | map({id: (.key | tonumber), now: (.value | at)} | select(.now)) | sort_by(-.id)
      | map({databaseId: .id, status: .now.run, conclusion: (.now.conclusion // "")})' "$jq_option" ;;
  "run view")
    answer "$at"' .["'"$3"'"] | at | {status: .run, conclusion: (.conclusion // ""),
      jobs: [{name: "Rust lint", status: "queued", conclusion: ""},
             (.build // empty | {name: "Rust build (shipped)", status, conclusion: (.conclusion // "")})]}' "$jq_option" ;;
  "run download")
    [ "$(name=--name option "$@")" = tddy-dist ] || exit 3
    dir=$(name=--dir option "$@"); mkdir -p "$dir"; printf 'built by run %s' "$3" > "$dir/tddy-daemon" ;;
  *) exit 3 ;;
esac`;

/** Runs the script while CI's runs, newest last, go through these moments. */
function waitFor(runs: Record<string, Moment[]>) {
  const bin = mkdtempSync(join(tmpdir(), "wait-for-rust-build-"));
  const command = (name: string, body: string) => {
    writeFileSync(join(bin, name), `#!/usr/bin/env bash\n${body}\n`);
    chmodSync(join(bin, name), 0o755);
  };
  writeFileSync(join(bin, "clock"), "0");
  writeFileSync(join(bin, "runs.json"), JSON.stringify(runs));
  command("gh", fakeGh(bin));
  command("date", `cat '${bin}/clock'`);
  // A script that never gives up ends here, after six hours.
  command("sleep", `now=$(( $(cat '${bin}/clock') + $1 )); echo "$now" > '${bin}/clock'; [ "$now" -lt 21600 ] || kill "$PPID"`);
  const dist = join(bin, "dist");
  const { exitCode, stdout, stderr } = Bun.spawnSync(["bash", SCRIPT, SHA, "pull_request", dist], {
    env: { PATH: `${bin}:${process.env.PATH ?? ""}` },
  });
  const daemon = join(dist, "tddy-daemon");
  return {
    exitCode,
    output: stdout.toString() + stderr.toString(),
    binaries: existsSync(daemon) ? readFileSync(daemon, "utf8") : "none",
    waited: Number(readFileSync(join(bin, "clock"), "utf8")),
  };
}

describe("wait-for-rust-build.sh", () => {
  test("waits as long as the build waits for a runner, and then fetches what it built", () => {
    const { exitCode, binaries } = waitFor({
      20: [queued(0), building(80 * MINUTE), built(90 * MINUTE, "success")],
    });

    expect(binaries).toBe("built by run 20");
    expect(exitCode).toBe(0);
  }, 30_000);

  test("gives up on a build that has been running for an hour", () => {
    const { exitCode, output, waited, binaries } = waitFor({ 20: [queued(0), building(10 * MINUTE)] });

    expect(output).toContain(`::error::CI's Rust build for ${SHA} has been running for an hour.`);
    expect(exitCode).toBe(1);
    expect(waited).toBeGreaterThanOrEqual(HOUR + 10 * MINUTE);
    expect(waited).toBeLessThan(HOUR + 15 * MINUTE);
    expect(binaries).toBe("none");
  }, 30_000);

  test("gives up when no run of the commit has built anything for an hour", () => {
    const { exitCode, output, waited } = waitFor({ 20: [finishedWithoutABuild(0)] });

    expect(output).toContain(`::error::No CI run for ${SHA} builds it.`);
    expect(exitCode).toBe(1);
    expect(waited).toBeGreaterThanOrEqual(HOUR);
    expect(waited).toBeLessThan(HOUR + 5 * MINUTE);
  }, 30_000);

  test("fails as soon as the build does", () => {
    const { exitCode, output, waited } = waitFor({ 20: [building(0), built(10 * MINUTE, "failure")] });

    expect(output).toContain(`::error::CI's Rust build for ${SHA} ended completed/failure`);
    expect(exitCode).toBe(1);
    expect(waited).toBeLessThan(15 * MINUTE);
  });

  test("passes over newer runs that build nothing", () => {
    const { exitCode, binaries } = waitFor({
      20: [building(0), built(10 * MINUTE, "success")],
      21: [built(0, "skipped")],
      22: [finishedWithoutABuild(0)],
      23: [cancelled(0)],
    });

    expect(binaries).toBe("built by run 20");
    expect(exitCode).toBe(0);
  });

  test("waits for the run that replaces a cancelled one", () => {
    const { exitCode, binaries } = waitFor({
      20: [building(0), built(10 * MINUTE, "cancelled"), cancelled(12 * MINUTE)],
      21: [queued(15 * MINUTE), building(80 * MINUTE), built(90 * MINUTE, "success")],
    });

    expect(binaries).toBe("built by run 21");
    expect(exitCode).toBe(0);
  }, 30_000);
});

describe("the VM check that deploys CI's binaries", () => {
  const workflow = Bun.YAML.parse(readFileSync(WORKFLOW, "utf8")) as any;
  const suite = workflow.jobs["vm-suite"];

  test("waits with the script", () => {
    const step = suite.steps.find((step: any) => step.name === "Wait for the deployable binaries from CI");

    expect(step.run.trim()).toBe('scripts/wait-for-rust-build.sh "$HEAD_SHA" "$EVENT" dist');
  });

  test("has the time a build in the queue takes", () => {
    const leg = suite.strategy.matrix.include.find((leg: any) => leg.slug === "cloudinit-nix-tddy");

    expect(leg.timeout_minutes).toBe(350);
  });
});
