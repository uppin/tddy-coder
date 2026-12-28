/**
 * Compiles everything the lint and the tests of the changed Rust code need, runs its tests, and lints it.
 *
 *   bun scripts/bazel-changed.ts build --selection <dir>
 *   bun scripts/bazel-changed.ts test --selection <dir> [--shard 3of6] [--discard-tested] [--failed-tests <file>]
 *   bun scripts/bazel-changed.ts lint --selection <dir>
 *
 * `<dir>` is what `scripts/bazel-affected.ts --changed-out <dir>` wrote. In CI each command is a job, and the last two
 * start from what the first compiled. `test` also links the programs, which the lint needs none of.
 *
 * Not run: tests that need something of the host (tagged `external`). They are linted when they changed. `test` links
 * them, and the programs, when they depend on what changed: nothing else shows that they still compile.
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
import { closeSync, existsSync, mkdtempSync, openSync, readFileSync, readSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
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

/**
 * Follows Bazel's event file and deletes the program of every test in `tests` that is done. `poll` reads what is new.
 * Bazel starts no test twice in one run and nothing else uses a test's program, so it misses none of them.
 */
export function discardTested(events: string, bin: string, tests: readonly string[]) {
  const waiting = new Set(tests);
  const total = { programs: 0, bytes: 0 };
  let offset = 0;
  let unfinished = Buffer.alloc(0);

  const discard = (label: string) => {
    const program = join(bin, label.slice(2).replace(":", "/"));
    if (!waiting.delete(label) || !existsSync(program)) return;
    total.bytes += statSync(program).size;
    total.programs += 1;
    rmSync(program);
  };
  const poll = () => {
    if (!existsSync(events)) return;
    const added = Buffer.alloc(statSync(events).size - offset);
    const file = openSync(events, "r");
    offset += readSync(file, added, 0, added.length, offset);
    closeSync(file);
    const read = Buffer.concat([unfinished, added]);
    const end = read.lastIndexOf("\n") + 1;
    unfinished = read.subarray(end);
    for (const line of read.subarray(0, end).toString().split("\n")) {
      const label = line.includes('"testSummary"') ? (JSON.parse(line) as BuildEvent).id.testSummary?.label : undefined;
      if (label) discard(label);
    }
  };
  return { poll, total };
}

const root = resolve(import.meta.dir, "..");
/** Runs a script of this repository with its output on this one's stderr. */
const run = (script: string, ...args: string[]) => spawnSync(join(root, "scripts", script), args, { cwd: root, stdio: ["ignore", 2, 2] }).status ?? 1;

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

/** Runs `bazel test` on `tests`, builds `linked` with them, and gives back its events. */
async function eventsOfTesting(tests: string[], linked: string[], discardsTested: boolean): Promise<BuildEvent[]> {
  const dir = mkdtempSync(join(tmpdir(), "bazel-changed-"));
  const events = join(dir, "events.json");
  const bin = discardsTested ? spawnSync(join(root, "scripts/bazel-run.sh"), ["info", "bazel-bin"], { cwd: root, encoding: "utf8" }).stdout.trim() : "";
  if (discardsTested && !bin) throw new Error("bazel-changed: Bazel does not say where the test programs are");
  const discard = discardTested(events, bin, discardsTested ? tests : []);
  const timer = setInterval(discard.poll, 500);
  const bazel = spawn(
    join(root, "scripts/bazel-run.sh"),
    ["test", ...COMMON, "--test_tag_filters=-external,-web", `--build_event_json_file=${events}`, `--target_pattern_file=${patternFile(dir, [...tests, ...linked])}`],
    { cwd: root, stdio: ["ignore", 2, 2] },
  );
  await new Promise((done) => bazel.on("close", done).on("error", done));
  clearInterval(timer);
  discard.poll();
  if (discardsTested) console.error(`bazel-changed: discarded ${discard.total.programs} test program(s), ${Math.round(discard.total.bytes / 1e6)} MB`);
  const lines = existsSync(events) ? readFileSync(events, "utf8").split("\n").filter((line) => line.trim() !== "") : [];
  return lines.map((line) => JSON.parse(line) as BuildEvent);
}

type TestOptions = { shard?: string; discards: boolean; failedTests?: string };

async function test(selection: string, { shard, discards, failedTests }: TestOptions): Promise<boolean> {
  const { targets: tests, count } = targetsIn(join(selection, "tests.txt"), shard);
  const { targets: linked, count: linkedCount } = targetsIn(join(selection, "link.txt"), shard);
  console.error(`bazel-changed: running the tests of ${count}, and linking ${linkedCount} that depend on the change`);
  if (tests.length + linked.length === 0) return true;
  const verdict = verdictOf(await eventsOfTesting(tests, linked, discards), tests);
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

const USAGE = "usage: bun scripts/bazel-changed.ts build|test|lint --selection <dir>, for test and lint [--shard 3of6], and for test [--discard-tested] [--failed-tests <file>]";

function argumentsOf(args: string[]) {
  try {
    const { positionals, values } = parseArgs({
      args,
      allowPositionals: true,
      options: { selection: { type: "string" }, shard: { type: "string" }, "discard-tested": { type: "boolean" }, "failed-tests": { type: "string" } },
    });
    const [command, ...rest] = positionals;
    const { selection, shard, "discard-tested": discards = false, "failed-tests": failedTests } = values;
    const ofTests = discards || failedTests !== undefined;
    const known = command === "test" || (command === "lint" && !ofTests) || (command === "build" && !ofTests && !shard);
    if (known && selection && rest.length === 0) return { command, selection: resolve(selection), shard, discards, failedTests };
  } catch {
    // an option there is none of
  }
  console.error(USAGE);
  process.exit(2);
}

if (import.meta.main) {
  const { command, selection, ...options } = argumentsOf(process.argv.slice(2));
  const passed = command === "build" ? build(selection) : command === "lint" ? lint(selection, options.shard) : await test(selection, options);
  process.exit(passed ? 0 : 1);
}
