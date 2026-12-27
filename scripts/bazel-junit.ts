/**
 * Turns the logs of Bazel's Rust tests into one JUnit report with a case per Rust test. Bazel's own
 * `test.xml` has one case per target, which says that a suite failed and not which test.
 *
 *   bun scripts/bazel-junit.ts --output-path "$(scripts/bazel-run.sh info output_path)" --out junit.xml
 *
 * With `--summary <file>` it also writes the counts and the failed tests as plain text, which is what
 * `scripts/ci-status.sh` prints.
 *
 * The CLI reads every `test.log` of every configuration under `--output-path`: a test built for a
 * platform of its own (`tddy-desktop`'s) leaves its log apart from the others, and `bazel-testlogs`
 * names only the default configuration's. Whether a target passed is what its `test.xml` says.
 */

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

/** One test target's `test.log`, and whether Bazel says the target passed. */
export type TargetLog = { target: string; passed: boolean; log: string };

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

/** The lines that say why a test failed: from its panic on, or else the end of its output. */
function whyOf(output: string): string[] {
  const lines = output.split("\n");
  const panicked = lines.findIndex((line) => PANIC_LINE.test(line));
  return panicked < 0 ? lines.slice(-MESSAGE_LINES) : lines.slice(panicked, panicked + MESSAGE_LINES);
}

/** The counts of every target together, then each failed test with its target and why it failed. */
export function summaryOf(logs: TargetLog[]): string {
  const cases = logs.flatMap((log) => casesOf(log).map((testCase) => ({ ...testCase, target: log.target })));
  const count = (outcome: Result["outcome"]) => cases.filter((testCase) => testCase.outcome === outcome).length;
  const failed = cases
    .filter((testCase) => testCase.outcome === "failed")
    .flatMap(({ target, name, output }) => [`✗ ${target} ${name}`, ...whyOf(output).map((line) => `    ${line}`)]);
  const counts = `${cases.length} tests run, ${count("passed")} passed, ${count("failed")} failed, ${count("ignored")} skipped`;
  return [counts, ...failed, ""].join("\n");
}

/** Bazel's verdict is on the first `<testsuite>` of `test.xml`; a target without one did not pass. */
function passedAccordingTo(testXml: string): boolean {
  if (!existsSync(testXml)) return false;
  const suite = readFileSync(testXml, "utf8").match(/<testsuite\s[^>]*>/)?.[0] ?? "";
  return suite.includes('errors="0"') && suite.includes('failures="0"');
}

/**
 * Every test target Bazel left a log for, whatever configuration it was built in:
 * `<outputPath>/<configuration>/testlogs/<package>/<name>/test.log` is `//<package>:<name>`.
 */
export function readTestlogs(outputPath: string): TargetLog[] {
  // A run that built nothing leaves no directory at all.
  if (!existsSync(outputPath)) return [];
  return readdirSync(outputPath)
    .map((configuration) => join(outputPath, configuration, "testlogs"))
    .filter((testlogs) => existsSync(testlogs))
    .flatMap(logsUnder)
    .sort((a, b) => (a.target < b.target ? -1 : 1));
}

function logsUnder(testlogs: string): TargetLog[] {
  return (readdirSync(testlogs, { recursive: true }) as string[])
    .filter((path) => basename(path) === "test.log")
    .map((path) => {
      const relative = dirname(path);
      const pkg = dirname(relative) === "." ? "" : dirname(relative);
      const directory = join(testlogs, relative);
      return {
        target: `//${pkg}:${basename(relative)}`,
        passed: passedAccordingTo(join(directory, "test.xml")),
        log: readFileSync(join(directory, "test.log"), "utf8"),
      };
    });
}

const USAGE = "usage: bun scripts/bazel-junit.ts --output-path <dir> --out <xml> [--summary <file>]";

/** Parse the CLI arguments; throws with the usage text on anything but the three flags, once each. */
export function parseCliArgs(argv: readonly string[]): { outputPath: string; out: string; summary?: string } {
  const values = new Map<string, string>();
  for (let i = 0; i < argv.length; i += 2) {
    if (!["--output-path", "--out", "--summary"].includes(argv[i]) || values.has(argv[i]) || argv[i + 1] === undefined) {
      throw new Error(`bazel-junit: unexpected argument '${argv[i]}'\n${USAGE}`);
    }
    values.set(argv[i], argv[i + 1]);
  }
  const [outputPath, out] = [values.get("--output-path"), values.get("--out")];
  if (!outputPath || !out) throw new Error(`bazel-junit: wrong arguments\n${USAGE}`);
  return { outputPath, out, summary: values.get("--summary") };
}

if (import.meta.main) {
  let args: ReturnType<typeof parseCliArgs>;
  try {
    args = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(2);
  }
  const runs = readTestlogs(args.outputPath);
  writeFileSync(args.out, junitOf(runs));
  if (args.summary) {
    mkdirSync(dirname(args.summary), { recursive: true });
    writeFileSync(args.summary, summaryOf(runs));
  }
  process.stderr.write(`bazel-junit: ${runs.length} test target(s) under ${args.outputPath}\n`);
}
