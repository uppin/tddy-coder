/**
 * Compiles everything the lint and the tests of the changed Rust code need, runs its tests, and lints it.
 *
 *   bun scripts/bazel-changed.ts build --selection <dir>
 *   bun scripts/bazel-changed.ts test --selection <dir> [--shard 3of6] [--discard-tested] [--failed-tests <file>]
 *   bun scripts/bazel-changed.ts test --host-tools --selection <dir> [--discard-tested] [--failed-tests <file>]
 *   bun scripts/bazel-changed.ts test --livekit --selection <dir> [--discard-tested] [--failed-tests <file>]
 *   bun scripts/bazel-changed.ts lint --selection <dir>
 *
 * `<dir>` is what `scripts/bazel-affected.ts --changed-out <dir>` wrote. In CI each command is a job, and all but the
 * first start from what that compiled. `test` also links the programs, which the lint needs none of.
 *
 * `test` runs no test that needs something of the host (tagged `external`). They are linted when they changed. `test`
 * links them, and the programs, when they depend on what changed: nothing else shows that they still compile.
 *
 * `test --host-tools` runs those of them that `<dir>/host-tests.txt` lists, with the host's tools, root and cgroups
 * (`--config=host-tools`, `host-root`, `cgroups`). It first asks `scripts/bazel-capabilities.sh` for what they need,
 * and a test that skips itself fails it (`scripts/bazel-skips.sh`). The cgroup tests need the Bazel server it starts
 * to be in a delegated cgroup: stop a running one, and run this inside such a unit.
 *
 * `test --livekit` runs those that `<dir>/livekit-tests.txt` lists, through `scripts/bazel-livekit.sh`, which starts one
 * LiveKit server for them and stops it.
 *
 * `--shard 3of6` tests or lints what `scripts/bazel-changed-shards.ts` gives to the third of six shards, and no other.
 *
 * `--discard-tested` deletes each test's program as soon as the test is done, because all of them together may not
 * fit on a runner beside the rest. Bazel links them again in the next run, so this is for CI only.
 *
 * `--failed-tests` writes the labels of the tests that failed to a file, one a line. A test that did not finish is not
 * among them.
 */
import { spawn, spawnSync } from "node:child_process";
import { closeSync, existsSync, fstatSync, mkdtempSync, openSync, readFileSync, readSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { HOST_CAPABILITIES } from "./bazel-affected";
import { targetsOfShard } from "./bazel-changed-shards";

/** The fields of one line of Bazel's `--build_event_json_file` this script reads. */
export type BuildEvent = {
  id: {
    actionCompleted?: { label?: string };
    testSummary?: { label?: string };
    targetCompleted?: { label?: string; aspect?: string };
  };
  action?: { type?: string; success?: boolean };
  testSummary?: { overallStatus?: string; totalNumCached?: number };
  aborted?: { reason?: string };
  finished?: { exitCode?: { name?: string; code?: number } };
};

export type Verdict = {
  /** the tests that have a result */
  ran: number;
  /** of those, the ones that passed before with the same inputs and did not run again */
  cached: number;
  failedTests: string[];
  /** tests that were asked for and have no result: never a pass */
  missingTests: string[];
  /** tests for another platform, which Bazel leaves out */
  skippedTests: string[];
  /** what failed and is not a test, such as code that does not compile */
  other: string[];
};

/** `bazel test`: everything passed, something did not build, a test failed, and there was no test to run. */
const [PASSED, BUILD_FAILED, TESTS_FAILED, NO_TESTS] = [0, 1, 3, 4];

export function verdictOf(events: BuildEvent[], expectedTests: readonly string[]): Verdict {
  const verdict: Verdict = { ran: 0, cached: 0, failedTests: [], missingTests: [], skippedTests: [], other: [] };
  const seen = new Set<string>();
  let exitCode: number | undefined;
  for (const { id, action, testSummary, aborted, finished } of events) {
    if (id.actionCompleted && !action?.success) {
      verdict.other.push(`${id.actionCompleted.label ?? "?"}: ${action?.type ?? "an action"} failed`);
    }
    if (id.testSummary && testSummary) {
      const label = id.testSummary.label ?? "?";
      const status = testSummary.overallStatus;
      if (status !== "PASSED" && status !== "FAILED" && status !== "TIMEOUT") continue; // it has no result
      seen.add(label);
      verdict.ran += 1;
      if (testSummary.totalNumCached) verdict.cached += 1;
      if (status !== "PASSED") verdict.failedTests.push(label);
    }
    if (id.targetCompleted && !id.targetCompleted.aspect && aborted?.reason === "SKIPPED") {
      const label = id.targetCompleted.label ?? "?";
      seen.add(label);
      if (expectedTests.includes(label)) verdict.skippedTests.push(label);
    }
    if (finished) exitCode = finished.exitCode?.code ?? 0;
  }
  verdict.missingTests = expectedTests.filter((label) => !seen.has(label));
  const accounted = verdict.failedTests.length + verdict.missingTests.length + verdict.other.length > 0;
  const passed = exitCode === PASSED || (exitCode === NO_TESTS && verdict.ran === 0);
  if (exitCode === undefined) verdict.other.push("Bazel did not finish");
  else if (!passed && (!accounted || ![BUILD_FAILED, TESTS_FAILED].includes(exitCode))) verdict.other.push(`Bazel exited ${exitCode}`);
  for (const key of ["failedTests", "other"] as const) verdict[key] = [...new Set(verdict[key])].sort();
  return verdict;
}

export const testsPass = ({ failedTests, missingTests, other }: Verdict) => failedTests.length + missingTests.length + other.length === 0;

/** `length` bytes of an open file from `position` on, or as many as it has. */
function bytesOf(file: number, position: number, length: number): Buffer {
  const bytes = Buffer.alloc(length);
  return bytes.subarray(0, readSync(file, bytes, 0, length, position));
}

/**
 * Follows Bazel's event file and deletes the program of every test in `tests` that is done. `poll` reads what is new.
 * Within one run Bazel starts no test twice and nothing else uses a test's program, so it misses none of them.
 *
 * Bazel runs the command again by itself when the remote cache lost a file it counted on. It then writes the event
 * file from the start and may link a program again, so everything here starts over too. The first line tells: it holds
 * the id of the run. The size alone does not, because the new file may have outgrown the old one between two polls.
 */
export function discardTested(events: string, bin: string, tests: readonly string[]) {
  const total = { programs: 0, bytes: 0 };
  const theStart = () => ({ waiting: new Set(tests), offset: 0, firstLine: Buffer.alloc(0), unfinished: Buffer.alloc(0) });
  let attempt = theStart();

  const discard = (label: string) => {
    const program = join(bin, label.slice(2).replace(":", "/"));
    if (!attempt.waiting.delete(label) || !existsSync(program)) return;
    total.bytes += statSync(program).size;
    total.programs += 1;
    rmSync(program);
  };
  const newLines = (): string[] => {
    const file = openSync(events, "r");
    try {
      const { size } = fstatSync(file);
      const startedOver = size < attempt.offset || !bytesOf(file, 0, attempt.firstLine.length).equals(attempt.firstLine);
      if (startedOver) attempt = theStart();
      const added = bytesOf(file, attempt.offset, size - attempt.offset);
      const read = Buffer.concat([attempt.unfinished, added]);
      const end = read.lastIndexOf("\n") + 1;
      if (attempt.firstLine.length === 0) attempt.firstLine = Buffer.from(read.subarray(0, read.indexOf("\n") + 1));
      attempt.offset += added.length;
      attempt.unfinished = Buffer.from(read.subarray(end));
      return read.subarray(0, end).toString().split("\n");
    } finally {
      closeSync(file);
    }
  };
  const poll = () => {
    if (!existsSync(events)) return;
    for (const line of newLines()) {
      const label = line.includes('"testSummary"') ? (JSON.parse(line) as BuildEvent).id.testSummary?.label : undefined;
      if (label) discard(label);
    }
  };
  return { poll, total };
}

const root = resolve(import.meta.dir, "..");
/** Runs a script of this repository with its output on this one's stderr. */
const run = (script: string, ...args: string[]) => spawnSync(join(root, "scripts", script), args, { cwd: root, stdio: ["ignore", 2, 2] }).status ?? 1;

/** The PATH `scripts/bazel-run.sh` gives Bazel, and so the tests `--config=host-tools` forwards it to. */
const CLEAN_PATH = "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/** The labels a file of the selection holds; the file must exist. */
const labelsOf = (file: string) => readFileSync(file, "utf8").split("\n").filter((line) => line !== "");

/** A target named for another platform is left out instead of failing the command. */
const COMMON = ["--keep_going", "--skip_incompatible_explicit_targets"];

function build(selection: string): boolean {
  const targets = join(selection, "build.txt");
  console.error(`bazel-changed: compiling what the lint and the tests of ${labelsOf(targets).length} target(s) need`);
  if (labelsOf(targets).length === 0) return true;
  // The libraries themselves, and of everything else only its dependencies: no program is linked here.
  const prerequisites = ["--aspects=//bazel:lint_prerequisites.bzl%lint_prerequisites", "--output_groups=lint_prerequisites"];
  return run("bazel-run.sh", "build", ...COMMON, ...prerequisites, `--target_pattern_file=${targets}`) === 0;
}

/** The targets of `shard` in a file of the selection, or all of them, and how many that is for the log. */
function targetsIn(file: string, shard?: string) {
  const all = labelsOf(file);
  const targets = shard ? targetsOfShard(all, shard) : all;
  return { targets, count: `${targets.length} target(s)${shard ? ` of ${all.length}, shard ${shard}` : ""}` };
}

/** Writes `targets` for `--target_pattern_file` into `dir`. */
function patternFile(dir: string, targets: string[]): string {
  const file = join(dir, "targets.txt");
  writeFileSync(file, targets.map((label) => `${label}\n`).join(""));
  return file;
}

/** The script that starts Bazel for a test run, with its arguments for these options and targets. */
type Launch = (options: string[], targets: string[], dir: string) => { script: string; args: string[] };

const bazelTest: Launch = (options, targets, dir) => ({
  script: "bazel-run.sh",
  args: ["test", ...options, `--target_pattern_file=${patternFile(dir, targets)}`],
});

/** Against one LiveKit server, which the script starts and stops. It takes the targets as arguments. */
const bazelTestWithLiveKit: Launch = (options, targets) => ({ script: "bazel-livekit.sh", args: [...options, ...targets] });

/**
 * Runs `bazel test` with `flags` on `targets`, deleting the programs of `discarded` as their tests are done, and gives
 * back its events and its exit status.
 */
async function runTests(flags: string[], targets: string[], discarded: string[], launch: Launch = bazelTest): Promise<{ events: BuildEvent[]; status: number }> {
  const dir = mkdtempSync(join(tmpdir(), "bazel-changed-"));
  const events = join(dir, "events.json");
  const bin = discarded.length > 0 ? spawnSync(join(root, "scripts/bazel-run.sh"), ["info", "bazel-bin"], { cwd: root, encoding: "utf8" }).stdout.trim() : "";
  if (discarded.length > 0 && !bin) throw new Error("bazel-changed: Bazel does not say where the test programs are");
  const discard = discardTested(events, bin, discarded);
  const timer = setInterval(discard.poll, 500);
  const { script, args } = launch([...COMMON, ...flags, `--build_event_json_file=${events}`], targets, dir);
  const bazel = spawn(join(root, "scripts", script), args, { cwd: root, stdio: ["ignore", 2, 2] });
  const status = await new Promise<number>((done) => bazel.on("close", (code) => done(code ?? 1)).on("error", () => done(1)));
  clearInterval(timer);
  discard.poll();
  if (discarded.length > 0) console.error(`bazel-changed: discarded ${discard.total.programs} test program(s), ${Math.round(discard.total.bytes / 1e6)} MB`);
  const lines = existsSync(events) ? readFileSync(events, "utf8").split("\n").filter((line) => line.trim() !== "") : [];
  return { events: lines.map((line) => JSON.parse(line) as BuildEvent), status };
}

/** Says how the tests went, and writes the failed ones to `failedTests`. */
function reportTests(verdict: Verdict, failedTests?: string): boolean {
  if (failedTests) writeFileSync(failedTests, verdict.failedTests.map((label) => `${label}\n`).join(""));
  const report = (what: string, labels: string[]) => {
    if (labels.length > 0) console.error(`bazel-changed: ${what}:\n${labels.map((label) => `  ${label}`).join("\n")}`);
  };
  report("for another platform, not run", verdict.skippedTests);
  report("failed tests", verdict.failedTests);
  report("tests without a result", verdict.missingTests);
  report("failed besides the tests", verdict.other);
  console.error(`bazel-changed: ${verdict.ran} test target(s): ${verdict.failedTests.length} failed, ${verdict.cached} passed before with the same inputs`);
  return testsPass(verdict);
}

type TestOptions = { shard?: string; discards: boolean; failedTests?: string };

async function test(selection: string, { shard, discards, failedTests }: TestOptions): Promise<boolean> {
  const { targets: tests, count } = targetsIn(join(selection, "tests.txt"), shard);
  const { targets: linked, count: linkedCount } = targetsIn(join(selection, "link.txt"), shard);
  console.error(`bazel-changed: running the tests of ${count}, and linking ${linkedCount} that depend on the change`);
  if (tests.length + linked.length === 0) return true;
  const { events } = await runTests(["--test_tag_filters=-external,-web"], [...tests, ...linked], discards ? tests : []);
  return reportTests(verdictOf(events, tests), failedTests);
}

async function testWithHostTools(selection: string, { discards, failedTests }: TestOptions): Promise<boolean> {
  const { targets: tests, count } = targetsIn(join(selection, "host-tests.txt"));
  console.error(`bazel-changed: running with the host's tools the tests of ${count}`);
  if (tests.length === 0) return true;
  const offered = spawnSync(join(root, "scripts/bazel-capabilities.sh"), ["require", ...HOST_CAPABILITIES], {
    env: { ...process.env, PATH: CLEAN_PATH },
    stdio: ["ignore", 2, 2],
  });
  if (offered.status !== 0) {
    console.error(`bazel-changed: this host does not offer the capabilities ${HOST_CAPABILITIES.join(", ")}`);
    return false;
  }
  const marker = join(mkdtempSync(join(tmpdir(), "bazel-changed-")), "started");
  writeFileSync(marker, "");
  const flags = [
    ...HOST_CAPABILITIES.map((capability) => `--config=${capability}`),
    // Each config filters for its own tag alone, and the last one would decide.
    `--test_tag_filters=${HOST_CAPABILITIES.join(",")}`,
    "--test_arg=--show-output", // for bazel-skips.sh: libtest drops what a passing test printed
    // The job offers these, so a test that finds one missing fails instead of skipping itself.
    `--test_env=TDDY_HOST_OFFERS=${HOST_CAPABILITIES.join(",")}`,
    "--test_output=all", // the job's log holds the log of a passing test too
  ];
  const { events, status } = await runTests(flags, tests, discards ? tests : []);
  const verdict = verdictOf(events, tests);
  const passed = reportTests(verdict, failedTests);
  const ofThisPlatform = tests.filter((label) => !verdict.skippedTests.includes(label));
  const skippedNothing = ofThisPlatform.length === 0 || run("bazel-skips.sh", String(status), marker, ...ofThisPlatform) === 0;
  if (!skippedNothing) console.error("bazel-changed: a test did not run on this host, which fails the run");
  return passed && skippedNothing;
}

async function testWithLiveKit(selection: string, { discards, failedTests }: TestOptions): Promise<boolean> {
  const { targets: tests, count } = targetsIn(join(selection, "livekit-tests.txt"));
  console.error(`bazel-changed: running against a LiveKit server the tests of ${count}`);
  if (tests.length === 0) return true; // without a label scripts/bazel-livekit.sh would run every LiveKit test
  const { events } = await runTests([], tests, discards ? tests : [], bazelTestWithLiveKit);
  return reportTests(verdictOf(events, tests), failedTests);
}

function lint(selection: string, shard?: string): boolean {
  const { targets, count } = targetsIn(join(selection, "check.txt"), shard);
  console.error(`bazel-changed: linting ${count}`);
  // The lint must first show that it can fail.
  const canaries = run("bazel-lint.sh", "--canaries") === 0;
  if (!canaries) console.error("bazel-changed: the lint did not reject its canaries, so its result means nothing");
  // A change can run an e2e rig and hold nothing to lint, such as a changed `.proto`.
  const list = () => `--target_pattern_file=${patternFile(mkdtempSync(join(tmpdir(), "bazel-changed-")), targets)}`;
  const clean = targets.length === 0 || run("bazel-run.sh", "build", ...COMMON, "--config=lint", "--config=format", list()) === 0;
  console.error(`bazel-changed: lint ${canaries && clean ? "clean" : "failed"}`);
  return canaries && clean;
}

const USAGE = "usage: bun scripts/bazel-changed.ts build|test|lint --selection <dir>, for test and lint [--shard 3of6], and for test [--discard-tested] [--failed-tests <file>] [--host-tools | --livekit, without --shard]";

function argumentsOf(args: string[]) {
  try {
    const { positionals, values } = parseArgs({
      args,
      allowPositionals: true,
      options: {
        selection: { type: "string" },
        shard: { type: "string" },
        "discard-tested": { type: "boolean" },
        "failed-tests": { type: "string" },
        "host-tools": { type: "boolean" },
        livekit: { type: "boolean" },
      },
    });
    const [command, ...rest] = positionals;
    const { selection, shard, "discard-tested": discards = false, "failed-tests": failedTests, "host-tools": hostTools = false, livekit = false } = values;
    const ofTests = discards || failedTests !== undefined || hostTools || livekit;
    const known = (command === "test" && !((hostTools || livekit) && shard) && !(hostTools && livekit)) || (command === "lint" && !ofTests) || (command === "build" && !ofTests && !shard);
    if (known && selection && rest.length === 0) return { command, selection: resolve(selection), shard, discards, failedTests, hostTools, livekit };
  } catch {
    // an option there is none of
  }
  console.error(USAGE);
  process.exit(2);
}

if (import.meta.main) {
  const { command, selection, hostTools, livekit, ...options } = argumentsOf(process.argv.slice(2));
  const testing = hostTools ? testWithHostTools : livekit ? testWithLiveKit : test;
  const passed = command === "build" ? build(selection) : command === "lint" ? lint(selection, options.shard) : await testing(selection, options);
  process.exit(passed ? 0 : 1);
}
