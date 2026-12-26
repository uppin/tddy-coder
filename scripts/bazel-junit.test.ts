import { describe, expect, test } from "bun:test";
import { junitOf, type TargetLog } from "./bazel-junit";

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

  test("escapes what XML cannot hold", () => {
    // Given
    const log = aFailedLogOf(
      "test compares ... FAILED",
      "---- compares stdout ----",
      'left: Some("<a & b>")\u001b[0m',
      "",
      "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
    );

    // When
    const report = junitOf([log]);

    // Then
    expect(report).toContain("&lt;a &amp; b&gt;");
    expect(report).not.toContain("\u001b");
  });
});
