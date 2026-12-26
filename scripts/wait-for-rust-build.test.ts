import { describe, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `scripts/wait-for-rust-build.sh` gets the binaries CI's `Rust build` made of a commit to the VM check
 * that deploys them. These tests run it with a `gh`, a `date` and a `sleep` of their own on `PATH`, so
 * hours of waiting for a runner pass at once.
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

const FAKE_GH = `
const [bin, ...args] = process.argv.slice(2);
const { readFileSync, mkdirSync, writeFileSync } = require("node:fs");
const now = Number(readFileSync(bin + "/clock", "utf8"));
const runs = JSON.parse(readFileSync(bin + "/runs.json", "utf8"));
const at = (id) => runs[id].filter((moment) => moment.at <= now).at(-1);
const option = (name) => args[args.indexOf(name) + 1];
const answer = (json) => {
  const { stdout, stderr, exitCode } = Bun.spawnSync(["jq", "-r", option("--jq")], { stdin: Buffer.from(JSON.stringify(json)) });
  process.stdout.write(stdout);
  process.stderr.write(stderr);
  process.exit(exitCode);
};
if (args[0] === "run" && args[1] === "list") {
  if (option("--commit") !== "${SHA}" || option("--event") !== "pull_request" || option("--workflow") !== "CI") process.exit(3);
  answer(Object.keys(runs).filter(at).sort((a, b) => b - a).map((id) => ({ databaseId: Number(id), status: at(id).run, conclusion: at(id).conclusion ?? "" })));
} else if (args[0] === "run" && args[1] === "view") {
  const { run, conclusion, build } = at(args[2]);
  const jobs = build ? [{ name: "Rust build", status: build.status, conclusion: build.conclusion ?? "" }] : [];
  answer({ status: run, conclusion: conclusion ?? "", jobs: [{ name: "Rust lint", status: "queued", conclusion: "" }, ...jobs] });
} else if (args[0] === "run" && args[1] === "download" && option("--name") === "tddy-dist") {
  mkdirSync(option("--dir"), { recursive: true });
  writeFileSync(option("--dir") + "/tddy-daemon", "built by run " + args[2]);
} else process.exit(3);
`;

/** Runs the script while CI's runs, newest last, go through these moments. */
function waitFor(runs: Record<string, Moment[]>) {
  const bin = mkdtempSync(join(tmpdir(), "wait-for-rust-build-"));
  const command = (name: string, body: string) => {
    writeFileSync(join(bin, name), `#!/usr/bin/env bash\n${body}\n`);
    chmodSync(join(bin, name), 0o755);
  };
  writeFileSync(join(bin, "clock"), "0");
  writeFileSync(join(bin, "runs.json"), JSON.stringify(runs));
  writeFileSync(join(bin, "gh.js"), FAKE_GH);
  command("gh", `exec '${process.execPath}' '${bin}/gh.js' '${bin}' "$@"`);
  command("date", `cat '${bin}/clock'`);
  // A script that never gives up ends here, after a day.
  command("sleep", `now=$(( $(cat '${bin}/clock') + $1 )); echo "$now" > '${bin}/clock'; [ "$now" -lt 86400 ] || kill "$PPID"`);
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
      20: [queued(0), building(3 * HOUR), built(3 * HOUR + 40 * MINUTE, "success")],
    });

    expect(binaries).toBe("built by run 20");
    expect(exitCode).toBe(0);
  }, 30_000);

  test("gives up on a build that has been running for an hour", () => {
    const { exitCode, output, waited, binaries } = waitFor({ 20: [queued(0), building(2 * HOUR)] });

    expect(output).toContain(`::error::CI's Rust build for ${SHA} has been running for an hour.`);
    expect(exitCode).toBe(1);
    expect(waited).toBeGreaterThanOrEqual(3 * HOUR);
    expect(waited).toBeLessThan(3 * HOUR + 5 * MINUTE);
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
      21: [queued(20 * MINUTE), building(90 * MINUTE), built(120 * MINUTE, "success")],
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
