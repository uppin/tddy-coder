/**
 * Compiles everything the lint of the changed Rust code needs, then tests and lints it at the same time.
 *
 *   bun scripts/bazel-changed.ts build --selection <dir>
 *   bun scripts/bazel-changed.ts check --selection <dir> [--discard-tested]
 *
 * `<dir>` is what `scripts/bazel-affected.ts --changed-out <dir>` wrote. `check` runs one `bazel test` with the
 * lint's aspects on, because one workspace runs one Bazel command at a time, and one command reuses what `build`
 * compiled. It links the programs, which the lint needs none of. Bazel runs a test although a lint finding failed its target, and the other way round; its event file
 * says which of the two failed. `check` prints `tests=` and `lint=` (`success` or `failure`) for $GITHUB_OUTPUT.
 *
 * Not run: tests that need something of the host (tagged `external`) and end-to-end tests (tagged `e2e`). They are
 * only linted.
 *
 * `--discard-tested` deletes each test's program as soon as the test is done, because all of them together do not
 * fit on a runner beside the rest. Bazel links them again in the next run, so this is for CI only.
 */
import { spawn, spawnSync } from "node:child_process";
import { closeSync, existsSync, mkdtempSync, openSync, readFileSync, readSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

/** The fields of one line of Bazel's `--build_event_json_file` this script reads. */
export type BuildEvent = {
  id: {
    actionCompleted?: { label?: string };
    testSummary?: { label?: string };
    targetCompleted?: { label?: string; aspect?: string };
  };
  action?: { type?: string; success?: boolean };
  testSummary?: { overallStatus?: string };
  aborted?: { reason?: string };
  finished?: { exitCode?: { name?: string; code?: number } };
};

export type Verdict = {
  /** the tests that ran */
  ran: number;
  failedTests: string[];
  /** tests that were asked for and have no result: never a pass */
  missingTests: string[];
  /** tests for another platform, which Bazel leaves out */
  skippedTests: string[];
  lintFindings: string[];
  /** what failed and is neither a test nor the lint: both checks fail on it */
  other: string[];
};

const LINT_ACTIONS = new Set(["Clippy", "Rustfmt"]);
/** `bazel test`: everything passed, a test failed, and there was no test to run. */
const [PASSED, TESTS_FAILED, NO_TESTS] = [0, 3, 4];

export function verdictOf(events: BuildEvent[], expectedTests: readonly string[]): Verdict {
  const verdict: Verdict = { ran: 0, failedTests: [], missingTests: [], skippedTests: [], lintFindings: [], other: [] };
  const seen = new Set<string>();
  let exitCode: number | undefined;
  for (const { id, action, testSummary, aborted, finished } of events) {
    if (id.actionCompleted && !action?.success) {
      const label = id.actionCompleted.label ?? "?";
      if (LINT_ACTIONS.has(action?.type ?? "")) verdict.lintFindings.push(label);
      else verdict.other.push(`${label}: ${action?.type ?? "an action"} failed`);
    }
    if (id.testSummary && testSummary) {
      const label = id.testSummary.label ?? "?";
      const status = testSummary.overallStatus;
      if (status !== "PASSED" && status !== "FAILED" && status !== "TIMEOUT") continue; // it has no result
      seen.add(label);
      verdict.ran += 1;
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
  const accounted = verdict.lintFindings.length + verdict.failedTests.length + verdict.missingTests.length + verdict.other.length > 0;
  const passed = exitCode === PASSED || (exitCode === NO_TESTS && verdict.ran === 0);
  if (exitCode === undefined) verdict.other.push("Bazel did not finish");
  else if (!passed && (!accounted || ![1, TESTS_FAILED].includes(exitCode))) verdict.other.push(`Bazel exited ${exitCode}`);
  for (const key of ["failedTests", "lintFindings", "other"] as const) verdict[key] = [...new Set(verdict[key])].sort();
  return verdict;
}

export const testsPass = ({ failedTests, missingTests, other }: Verdict) => failedTests.length + missingTests.length + other.length === 0;
export const lintPasses = ({ lintFindings, other }: Verdict) => lintFindings.length + other.length === 0;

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
/** Runs a script of this repository with its output on this one's stderr; stdout is for $GITHUB_OUTPUT. */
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

async function check(selection: string, discardsTested: boolean): Promise<boolean> {
  const targets = join(selection, "check.txt");
  const tests = labelsOf(join(selection, "tests.txt"));
  console.error(`bazel-changed: linting ${labelsOf(targets).length} target(s) and running ${tests.length} test target(s)`);
  // The lint must first show that it can fail.
  const canaries = run("bazel-lint.sh", "--canaries") === 0;
  const events = join(mkdtempSync(join(tmpdir(), "bazel-changed-")), "events.json");
  const bin = discardsTested ? spawnSync(join(root, "scripts/bazel-run.sh"), ["info", "bazel-bin"], { cwd: root, encoding: "utf8" }).stdout.trim() : "";
  if (discardsTested && !bin) throw new Error("bazel-changed: Bazel does not say where the test programs are");
  const discard = discardTested(events, bin, discardsTested ? tests : []);
  const timer = setInterval(discard.poll, 500);
  const arguments_ = [
    "test",
    ...COMMON,
    "--config=lint",
    "--config=format",
    "--test_tag_filters=-external,-e2e",
    `--build_event_json_file=${events}`,
    `--target_pattern_file=${targets}`,
  ];
  const bazel = spawn(join(root, "scripts/bazel-run.sh"), arguments_, { cwd: root, stdio: ["ignore", 2, 2] });
  await new Promise((done) => bazel.on("close", done).on("error", done));
  clearInterval(timer);
  discard.poll();
  if (discardsTested) console.error(`bazel-changed: discarded ${discard.total.programs} test program(s), ${Math.round(discard.total.bytes / 1e6)} MB`);
  const lines = existsSync(events) ? readFileSync(events, "utf8").split("\n").filter((line) => line.trim() !== "") : [];
  const verdict = verdictOf(lines.map((line) => JSON.parse(line) as BuildEvent), tests);

  const report = (what: string, labels: string[]) => {
    if (labels.length > 0) console.error(`bazel-changed: ${what}:\n${labels.map((label) => `  ${label}`).join("\n")}`);
  };
  report("for another platform, not run", verdict.skippedTests);
  report("failed tests", verdict.failedTests);
  report("tests without a result", verdict.missingTests);
  report("lint findings in", verdict.lintFindings);
  report("failed besides the tests and the lint", verdict.other);
  if (!canaries) console.error("bazel-changed: the lint did not reject its canaries, so its result means nothing");
  const lint = canaries && lintPasses(verdict);
  console.error(`bazel-changed: ${verdict.ran} test target(s) ran, ${verdict.failedTests.length} failed; lint ${lint ? "clean" : "failed"}`);
  console.log(`tests=${testsPass(verdict) ? "success" : "failure"}\nlint=${lint ? "success" : "failure"}`);
  return testsPass(verdict) && lint;
}

if (import.meta.main) {
  const [command, flag, selection, discard, ...rest] = process.argv.slice(2);
  const discards = discard === "--discard-tested" && command === "check";
  if (!["build", "check"].includes(command) || flag !== "--selection" || !selection || (discard && !discards) || rest.length > 0) {
    console.error("usage: bun scripts/bazel-changed.ts build --selection <dir> | check --selection <dir> [--discard-tested]");
    process.exit(2);
  }
  const passed = command === "build" ? build(resolve(selection)) : await check(resolve(selection), discards);
  process.exit(passed ? 0 : 1);
}
