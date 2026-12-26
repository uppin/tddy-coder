import { describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { flakyWarnings, junitOf, readTestlogs, type TargetLog } from "./bazel-junit";

/** The Bazel check's report names Rust tests, as the cargo jobs' reports do. */

const TARGET = "//packages/tddy-askpass:tddy-askpass-unit";

const aLogOf = (...lines: string[]): TargetLog => ({ target: TARGET, passed: true, log: `${lines.join("\n")}\n` });
const aFailedLogOf = (...lines: string[]): TargetLog => ({ ...aLogOf(...lines), passed: false });

/** The tags of `report`, attributes included, text left out. */
const tagsOf = (report: string, name: string) => report.match(new RegExp(`<${name}\\b[^>]*>`, "g")) ?? [];

describe("junitOf", () => {
  test("has one case per Rust test, under its target", () => {
    // Given
    const log = aLogOf(
      "running 2 tests",
      "test prompt::tests::asks_once ... ok",
      "test prompt::tests::hides_the_answer ... ok",
      "",
      "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(tagsOf(report, "testsuite")).toEqual([expect.stringContaining(`name="${TARGET}"`)]);
    expect(tagsOf(report, "testsuite")[0]).toContain('tests="2"');
    expect(tagsOf(report, "testcase")).toEqual([
      expect.stringContaining('name="prompt::tests::asks_once"'),
      expect.stringContaining('name="prompt::tests::hides_the_answer"'),
    ]);
  });

  test("a failed test carries its own output", () => {
    // Given
    const log = aFailedLogOf(
      "running 2 tests",
      "test asks_once ... FAILED",
      "test hides_the_answer ... ok",
      "",
      "failures:",
      "",
      "---- asks_once stdout ----",
      "assertion failed: asked twice",
      "",
      "failures:",
      "    asks_once",
      "",
      "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(tagsOf(report, "failure")).toHaveLength(1);
    expect(report).toMatch(/<testcase[^>]*name="asks_once"[^>]*>\s*<failure[^>]*>[^<]*asked twice/);
  });

  test("an ignored test is reported as skipped", () => {
    // Given
    const log = aLogOf(
      "running 1 test",
      "test boots_a_guest ... ignored, needs a base image",
      "test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(tagsOf(report, "skipped")).toHaveLength(1);
  });

  test("a target that died before its summary is a failure, not a target without tests", () => {
    // Given
    const log = aFailedLogOf("running 2 tests", "test asks_once ... ok", "Segmentation fault");

    // When
    const report = junitOf([log]);

    // Then
    expect(report).toMatch(new RegExp(`<testcase[^>]*name="${TARGET}"[^>]*>\\s*<failure`));
  });

  test("reads a result that arrives after the output of a child process", () => {
    // Given: what libtest prints when it runs one test at a time and that test's child writes to stdout
    const log = aLogOf(
      "running 1 test",
      "test runs_a_helper ... from a child",
      "ok",
      "",
      "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(tagsOf(report, "testcase")).toEqual([expect.stringContaining('name="runs_a_helper"')]);
    expect(tagsOf(report, "failure")).toEqual([]);
  });

  test("names the test that was running when its target died", () => {
    // Given
    const log = aFailedLogOf("running 2 tests", "test dumps_core ... Aborted");

    // When
    const report = junitOf([log]);

    // Then
    expect(report).toMatch(/<testcase[^>]*name="dumps_core"[^>]*>\s*<failure/);
  });

  test("a panic gives the case its source line and the failure its assertion", () => {
    // Given
    const log = aFailedLogOf(
      "test asks_once ... FAILED",
      "---- asks_once stdout ----",
      "thread 'asks_once' (2027108) panicked at packages/tddy-askpass/src/prompt.rs:7:5:",
      "asked twice",
      "",
      "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(tagsOf(report, "testcase")[0]).toContain('file="packages/tddy-askpass/src/prompt.rs" line="7"');
    expect(tagsOf(report, "failure")[0]).toContain("asked twice");
  });

  test("escapes what XML cannot hold", () => {
    // Given
    const log = aFailedLogOf(
      "test compares ... FAILED",
      "---- compares stdout ----",
      'left: Some("<a & b>")\u001b[0m\u0007\u0000',
      "",
      "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(report).toContain("&lt;a &amp; b&gt;");
    expect(report).not.toContain("\u001b");
    expect(report).not.toContain("\u0007");
    expect(report).not.toContain("\u0000");
  });
});

/** A `bazel-testlogs` tree holding one target, `//packages/tddy-askpass:tddy-askpass-unit`. */
function testlogsOfOneTarget({ errors, attempts = [] }: { errors: number; attempts?: string[] }): string {
  const testlogs = mkdtempSync(join(tmpdir(), "testlogs-"));
  const target = join(testlogs, "packages", "tddy-askpass", "tddy-askpass-unit");
  mkdirSync(join(target, "test_attempts"), { recursive: true });
  writeFileSync(join(target, "test.log"), "test asks_once ... ok\n");
  writeFileSync(join(target, "test.xml"), `<testsuites>\n  <testsuite name="t" failures="0" errors="${errors}">`);
  attempts.forEach((log, i) => writeFileSync(join(target, "test_attempts", `attempt_${i + 1}.log`), log));
  return testlogs;
}

describe("readTestlogs", () => {
  test("names each log's target and takes its verdict from test.xml", () => {
    // Given
    const testlogs = testlogsOfOneTarget({ errors: 1 });

    // When
    const runs = readTestlogs(testlogs);

    // Then
    expect(runs.map(({ target, passed }) => ({ target, passed }))).toEqual([{ target: TARGET, passed: false }]);
  });

  test("a target that passed on a retry is warned about, with the test that failed first", () => {
    // Given
    const testlogs = testlogsOfOneTarget({ errors: 0, attempts: ["test asks_once ... FAILED\n"] });

    // When
    const warnings = flakyWarnings(readTestlogs(testlogs));

    // Then
    expect(warnings).toEqual([expect.stringContaining(`${TARGET} passed only after 1 failed attempt(s): asks_once`)]);
  });

  test("a run that tested nothing has no targets to report", () => {
    // Given: Bazel creates bazel-testlogs only when it runs a test
    const testlogs = join(mkdtempSync(join(tmpdir(), "testlogs-")), "never-written");

    // When
    const runs = readTestlogs(testlogs);

    // Then
    expect(runs).toEqual([]);
  });

  test("a target that passed at once is not warned about", () => {
    // Given
    const testlogs = testlogsOfOneTarget({ errors: 0 });

    // When
    const warnings = flakyWarnings(readTestlogs(testlogs));

    // Then
    expect(warnings).toEqual([]);
  });
});
