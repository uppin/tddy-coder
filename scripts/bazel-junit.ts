/**
 * Turns the logs of Bazel's Rust tests into one JUnit report with a case per Rust test. Bazel's own
 * `test.xml` has one case per target, which says that a suite failed and not which test.
 *
 *   bun scripts/bazel-junit.ts --testlogs "$(scripts/bazel-run.sh info bazel-testlogs)" --out junit.xml
 *
 * The CLI reads every `test.log` under `--testlogs`; whether a target passed is what its `test.xml`
 * says. Under `--flaky_test_attempts` Bazel keeps the failed attempts beside the log, and a target
 * that passed only on a later one is printed as a `::warning::` that names what failed before.
 */

import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

/** One test target's `test.log`, and whether Bazel says the target passed. */
export type TargetLog = { target: string; passed: boolean; log: string };

/** A target as Bazel left it: its log, its verdict, and the logs of the attempts that failed first. */
export type TargetRun = TargetLog & { earlierAttempts: string[] };

type Result = { outcome: "passed" | "failed" | "ignored"; reason?: string };
type TestCase = Result & { name: string; output: string };

/** `test a::b ... ok`; the result can also arrive on a later line, after a child process's output. */
const TEST_LINE = /^test (\S+)(?: - should panic)? \.\.\. (.*)$/;
/** The header of one failed test's captured output. */
const OUTPUT_HEADER = /^---- (\S+) stdout ----$/;
const SUMMARY_LINE = /^test result: /;
const PANIC_LINE = /^thread '.*' (?:\(\d+\) )?panicked at (.+):(\d+):\d+:$/;

/** How much of its log the case of a target that failed without a failed test carries. */
const TAIL_LINES = 100;
/** Lines from the `panicked at` line on that make a failure's message. */
const MESSAGE_LINES = 10;

/** The text without terminal colours and without the characters XML 1.0 cannot hold. */
const printable = (text: string) =>
  text.replace(/\u001b\[[0-?]*[ -/]*[@-~]/g, "").replace(/[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\u{10000}-\u{10ffff}]/gu, "");

function resultOf(text: string): Result | null {
  if (text === "ok") return { outcome: "passed" };
  if (text === "FAILED") return { outcome: "failed" };
  const ignored = text.match(/^ignored(?:, (.*))?$/);
  return ignored ? { outcome: "ignored", reason: ignored[1] } : null;
}

/** The case of a test libtest named. `result` is null when it started and never reported one. */
function caseOf(name: string, result: Result | null, captured: string[] | undefined, finished: boolean): TestCase {
  const output = (captured ?? []).join("\n").trim();
  if (result) return { name, output, ...result };
  // It passed if the run reached its summary without printing a failure's output for it.
  if (finished && !captured) return { name, output, outcome: "passed" };
  return { name, output: output || "the test reported no result", outcome: "failed" };
}

/** The tests libtest named in `log`, in the order it did. */
function testsIn(log: string): TestCase[] {
  const results = new Map<string, Result | null>();
  const outputs = new Map<string, string[]>();
  let captured: string[] | null = null;
  let running: string | null = null;
  let finished = false;

  for (const line of log.split("\n")) {
    const header = line.match(OUTPUT_HEADER);
    if (header) {
      captured = [];
      outputs.set(header[1], captured);
      running = null;
      continue;
    }
    // Captured output may hold another test run's lines: nothing in it names a test of this one.
    if (captured && line !== "failures:" && !SUMMARY_LINE.test(line)) {
      captured.push(line);
      continue;
    }
    captured = null;
    if (SUMMARY_LINE.test(line)) {
      finished = true;
      continue;
    }
    const test = line.match(TEST_LINE);
    if (test) {
      const result = resultOf(test[2]);
      results.set(test[1], result);
      running = result ? null : test[1];
      continue;
    }
    const late = running === null ? null : resultOf(line);
    if (running !== null && late) {
      results.set(running, late);
      running = null;
    }
  }

  return [...results].map(([name, result]) => caseOf(name, result, outputs.get(name), finished));
}

/** The cases of one target, with one for the target itself when it failed and no test says why. */
function casesOf({ target, passed, log }: TargetLog): TestCase[] {
  const text = printable(log);
  const cases = testsIn(text);
  if (passed || cases.some((testCase) => testCase.outcome === "failed")) return cases;
  const tail = text.trimEnd().split("\n").slice(-TAIL_LINES).join("\n");
  return [...cases, { name: target, outcome: "failed", output: tail }];
}

const escapeText = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const escapeAttribute = (text: string) =>
  escapeText(text).replace(/"/g, "&quot;").replace(/\n/g, "&#10;").replace(/\r/g, "&#13;").replace(/\t/g, "&#9;");
const attributes = (values: Record<string, string | number | undefined>) =>
  Object.entries(values)
    .filter(([, value]) => value !== undefined)
    .map(([name, value]) => ` ${name}="${escapeAttribute(String(value))}"`)
    .join("");

/** One `<testcase>`. A panic gives the failure its message and the case its source line. */
function testCaseXml(target: string, { name, outcome, output, reason }: TestCase): string {
  const identity = { name, classname: target };
  if (outcome === "passed") return `    <testcase${attributes(identity)}/>`;
  if (outcome === "ignored") {
    return [`    <testcase${attributes(identity)}>`, `      <skipped${attributes({ message: reason })}/>`, "    </testcase>"].join("\n");
  }
  const lines = output.split("\n");
  const panicked = lines.findIndex((line) => PANIC_LINE.test(line));
  const [, file, line] = lines[panicked]?.match(PANIC_LINE) ?? [];
  const message = panicked < 0 ? undefined : lines.slice(panicked, panicked + MESSAGE_LINES).join("\n");
  return [
    `    <testcase${attributes({ ...identity, file, line })}>`,
    `      <failure${attributes({ message })}>${escapeText(output)}</failure>`,
    "    </testcase>",
  ].join("\n");
}

/**
 * The report: a `testsuite` per target, a `testcase` per line libtest printed (`test a::b ... ok`), its
 * captured output inside a `failure`, `skipped` for an ignored test. A target that failed without a
 * failed test (it crashed, timed out, or never ran) gets one failed case named after the target.
 */
export function junitOf(logs: TargetLog[]): string {
  const suites = logs.map((log) => {
    const cases = casesOf(log);
    const count = (outcome: Result["outcome"]) => cases.filter((testCase) => testCase.outcome === outcome).length;
    const counts = { name: log.target, tests: cases.length, failures: count("failed"), skipped: count("ignored") };
    const body = cases.map((testCase) => testCaseXml(log.target, testCase));
    return [`  <testsuite${attributes(counts)}>`, ...body, "  </testsuite>"].join("\n");
  });
  return ['<?xml version="1.0" encoding="UTF-8"?>', "<testsuites>", ...suites, "</testsuites>", ""].join("\n");
}

/** Bazel's verdict is on the first `<testsuite>` of `test.xml`; a target without one did not pass. */
function passedAccordingTo(testXml: string): boolean {
  if (!existsSync(testXml)) return false;
  const suite = readFileSync(testXml, "utf8").match(/<testsuite\s[^>]*>/)?.[0] ?? "";
  return suite.includes('errors="0"') && suite.includes('failures="0"');
}

function attemptLogs(directory: string): string[] {
  if (!existsSync(directory)) return [];
  return readdirSync(directory)
    .filter((file) => file.endsWith(".log"))
    .sort()
    .map((file) => readFileSync(join(directory, file), "utf8"));
}

/** Every test target Bazel left a log for; `<testlogs>/<package>/<name>/test.log` is `//<package>:<name>`. */
export function readTestlogs(testlogs: string): TargetRun[] {
  // A run that tested nothing leaves no directory at all.
  if (!existsSync(testlogs)) return [];
  return (readdirSync(testlogs, { recursive: true }) as string[])
    .filter((path) => basename(path) === "test.log")
    .sort()
    .map((path) => {
      const relative = dirname(path);
      const pkg = dirname(relative) === "." ? "" : dirname(relative);
      const directory = join(testlogs, relative);
      return {
        target: `//${pkg}:${basename(relative)}`,
        passed: passedAccordingTo(join(directory, "test.xml")),
        log: readFileSync(join(directory, "test.log"), "utf8"),
        earlierAttempts: attemptLogs(join(directory, "test_attempts")),
      };
    });
}

/** A workflow-command warning per target that passed only on a retry, so a retry never hides a flake. */
export function flakyWarnings(runs: TargetRun[]): string[] {
  return runs
    .filter((run) => run.passed && run.earlierAttempts.length > 0)
    .map(({ target, earlierAttempts }) => {
      const failed = earlierAttempts
        .flatMap((log) => casesOf({ target, passed: false, log }))
        .filter((testCase) => testCase.outcome === "failed");
      const names = [...new Set(failed.map((testCase) => testCase.name))].join(", ");
      const message = `${target} passed only after ${earlierAttempts.length} failed attempt(s): ${names}`;
      return `::warning title=Flaky Bazel test::${message.replace(/%/g, "%25")}`;
    });
}

const USAGE = "usage: bun scripts/bazel-junit.ts --testlogs <dir> --out <xml>";

/** Parse the CLI arguments; throws with the usage text on anything but the two flags, once each. */
export function parseCliArgs(argv: readonly string[]): { testlogs: string; out: string } {
  const values = new Map<string, string>();
  for (let i = 0; i < argv.length; i += 2) {
    if (!["--testlogs", "--out"].includes(argv[i]) || values.has(argv[i]) || argv[i + 1] === undefined) {
      throw new Error(`bazel-junit: unexpected argument '${argv[i]}'\n${USAGE}`);
    }
    values.set(argv[i], argv[i + 1]);
  }
  const [testlogs, out] = [values.get("--testlogs"), values.get("--out")];
  if (!testlogs || !out) throw new Error(`bazel-junit: wrong arguments\n${USAGE}`);
  return { testlogs, out };
}

if (import.meta.main) {
  let args: { testlogs: string; out: string };
  try {
    args = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(2);
  }
  const runs = readTestlogs(args.testlogs);
  writeFileSync(args.out, junitOf(runs));
  process.stderr.write(`bazel-junit: ${runs.length} test target(s) under ${args.testlogs}\n`);
  for (const warning of flakyWarnings(runs)) process.stdout.write(`${warning}\n`);
}
