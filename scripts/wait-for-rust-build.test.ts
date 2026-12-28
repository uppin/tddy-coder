import { describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `scripts/wait-for-rust-build.sh` gets the binaries CI's `Rust build` made of a commit to the VM check
 * that deploys them. These tests run it with a `gh`, a `date` and a `sleep` of their own, on a clock that
 * only `sleep` moves. The clock goes in large steps, from one change of CI's runs to the next, so hours in
 * the queue take the script a few rounds and the tests do not depend on how fast the host starts processes.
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

/** The longest step of the clock when nothing changes: how closely the tests see when the script gives up. */
const LONGEST_STEP = 10 * MINUTE;

/** What GitHub answers about `runs` at the moment `now`: its list of runs, newest first, and each run with its jobs. */
function githubAt(now: number, runs: Record<string, Moment[]>) {
  const started = Object.entries(runs)
    .map(([id, moments]) => ({ id: Number(id), now: moments.filter(({ at }) => at <= now).at(-1) }))
    .flatMap(({ id, now }) => (now ? [{ id, ...now }] : []))
    .sort((a, b) => b.id - a.id);
  return {
    list: started.map(({ id, run, conclusion = "" }) => ({ databaseId: id, status: run, conclusion })),
    views: started.map(({ id, run, conclusion = "", build }) => ({
      id,
      view: {
        status: run,
        conclusion,
        jobs: [
          { name: "Rust lint", status: "queued", conclusion: "" },
          ...(build ? [{ name: "Rust build (shipped)", conclusion: "", ...build }] : []),
        ],
      },
    })),
  };
}

/**
 * `gh`, `date` and `sleep` as functions of the script's own shell, so a round starts `jq` and no other program. `gh` answers
 * from the files of the last change, through the script's own `--jq`. `sleep` takes at least the time it was asked for.
 */
const fakes = (dir: string, changes: number[]) => `
clock=0
changes=(${changes.join(" ")})
date() { echo "$clock"; }
sleep() {
  local change step=${LONGEST_STEP}
  for change in "\${changes[@]}"; do
    if [ "$change" -gt "$clock" ] && [ $((change - clock)) -lt "$step" ]; then step=$((change - clock)); fi
  done
  if [ "$1" -gt "$step" ]; then step=$1; fi
  clock=$((clock + step))
  echo "$clock" > '${dir}/clock'
  if [ "$clock" -ge ${6 * HOUR} ]; then exit 99; fi # a script that never gives up ends here
}
gh() {
  local change last=0 what="$1 $2" run=$3 commit event workflow name dir question
  while [ $# -gt 1 ]; do
    case "$1" in
      --commit) commit=$2 ;; --event) event=$2 ;; --workflow) workflow=$2 ;;
      --name) name=$2 ;; --dir) dir=$2 ;; --jq) question=$2 ;;
    esac
    shift
  done
  for change in "\${changes[@]}"; do if [ "$change" -le "$clock" ]; then last=$change; fi; done
  case "$what" in
    "run list")
      [ "$commit/$event/$workflow" = "${SHA}/pull_request/CI" ] || return 3
      jq -r "$question" "${dir}/$last.list.json" ;;
    "run view") jq -r "$question" "${dir}/$last.run-$run.json" ;;
    "run download")
      [ "$name" = tddy-dist ] || return 3
      mkdir -p "$dir"; printf 'built by run %s' "$run" > "$dir/tddy-daemon" ;;
    *) return 3 ;;
  esac
}
`;

/** Runs the script while CI's runs, newest last, go through these moments. */
function waitFor(runs: Record<string, Moment[]>) {
  const dir = mkdtempSync(join(tmpdir(), "wait-for-rust-build-"));
  const changes = [...new Set([0, ...Object.values(runs).flatMap((moments) => moments.map(({ at }) => at))])].sort(
    (a, b) => a - b,
  );
  for (const change of changes) {
    const { list, views } = githubAt(change, runs);
    writeFileSync(join(dir, `${change}.list.json`), JSON.stringify(list));
    for (const { id, view } of views) writeFileSync(join(dir, `${change}.run-${id}.json`), JSON.stringify(view));
  }
  writeFileSync(join(dir, "clock"), "0");
  writeFileSync(join(dir, "fakes.sh"), fakes(dir, changes));
  const dist = join(dir, "dist");
  // Bash reads the file BASH_ENV names before it runs a script.
  const { exitCode, stdout, stderr } = Bun.spawnSync(["bash", SCRIPT, SHA, "pull_request", dist], {
    env: { PATH: process.env.PATH ?? "", BASH_ENV: join(dir, "fakes.sh") },
  });
  const daemon = join(dist, "tddy-daemon");
  const output = stdout.toString() + stderr.toString();
  return {
    exitCode,
    output,
    binaries: existsSync(daemon) ? readFileSync(daemon, "utf8") : "none",
    waited: Number(readFileSync(join(dir, "clock"), "utf8")),
    looks: output.split("\n").filter((line) => line.endsWith("waiting…")).length,
  };
}

describe("wait-for-rust-build.sh", () => {
  test("waits as long as the build waits for a runner, and then fetches what it built", () => {
    const { exitCode, binaries } = waitFor({
      20: [queued(0), building(80 * MINUTE), built(90 * MINUTE, "success")],
    });

    expect(binaries).toBe("built by run 20");
    expect(exitCode).toBe(0);
  });

  test("gives up on a build that has been running for an hour", () => {
    const { exitCode, output, waited, binaries } = waitFor({ 20: [queued(0), building(10 * MINUTE)] });

    expect(output).toContain(`::error::CI's Rust build for ${SHA} has been running for an hour.`);
    expect(exitCode).toBe(1);
    expect(waited).toBeGreaterThanOrEqual(HOUR + 10 * MINUTE);
    expect(waited).toBeLessThan(HOUR + 15 * MINUTE);
    expect(binaries).toBe("none");
  });

  test("gives up when no run of the commit has built anything for an hour", () => {
    const { exitCode, output, waited } = waitFor({ 20: [finishedWithoutABuild(0)] });

    expect(output).toContain(`::error::No CI run for ${SHA} builds it.`);
    expect(exitCode).toBe(1);
    expect(waited).toBeGreaterThanOrEqual(HOUR);
    expect(waited).toBeLessThan(HOUR + 5 * MINUTE);
  });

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
  });
});

describe("the clock of these tests", () => {
  test("takes the script through ninety minutes of waiting in a few rounds", () => {
    const { waited, looks } = waitFor({ 20: [queued(0), building(80 * MINUTE), built(90 * MINUTE, "success")] });

    expect(waited).toBe(90 * MINUTE);
    expect(looks).toBeLessThanOrEqual((90 * MINUTE) / LONGEST_STEP);
  });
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
