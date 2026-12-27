import { describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { junitOf, parseCliArgs, readTestlogs, summaryOf, type TargetLog } from "./bazel-junit";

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

/** Bazel's output directory after the target `<pkg>:<name>` ran in `configuration`. */
function anOutputPathOf(...targets: { configuration: string; pkg: string; name: string; errors: number }[]): string {
  const outputPath = mkdtempSync(join(tmpdir(), "bazel-out-"));
  for (const { configuration, pkg, name, errors } of targets) {
    const target = join(outputPath, configuration, "testlogs", pkg, name);
    mkdirSync(target, { recursive: true });
    writeFileSync(join(target, "test.log"), "test asks_once ... ok\n");
    writeFileSync(join(target, "test.xml"), `<testsuites>\n  <testsuite name="t" failures="0" errors="${errors}">`);
  }
  return outputPath;
}

describe("summaryOf", () => {
  const aLog = (target: string, passed: boolean, lines: string[]): TargetLog => ({ target, passed, log: lines.join("\n") });

  test("opens with the counts of every target together", () => {
    const summary = summaryOf([
      aLog("//a:one", true, ["test works ... ok", "test later ... ignored, needs a jail", "test result: ok."]),
      aLog("//b:two", true, ["test also_works ... ok", "test result: ok."]),
    ]);

    expect(summary).toBe("3 tests run, 2 passed, 0 failed, 1 skipped\n");
  });

  test("names each failed test with its target and what it panicked with", () => {
    const summary = summaryOf([
      aLog("//a:one", false, [
        "test adds ... FAILED",
        "",
        "failures:",
        "",
        "---- adds stdout ----",
        "some logging",
        "thread 'adds' panicked at a.rs:3:5:",
        "one is not two",
        "",
        "failures:",
        "test result: FAILED.",
      ]),
    ]);

    expect(summary.split("\n").slice(0, 4)).toEqual([
      "1 tests run, 0 passed, 1 failed, 0 skipped",
      "✗ //a:one adds",
      "    thread 'adds' panicked at a.rs:3:5:",
      "    one is not two",
    ]);
    expect(summary).not.toContain("some logging");
  });

  test("the command takes a summary file beside the report, and does without one", () => {
    expect(parseCliArgs(["--output-path", "bazel-out", "--out", "junit.xml", "--summary", "s.txt"]).summary).toBe("s.txt");
    expect(parseCliArgs(["--output-path", "bazel-out", "--out", "junit.xml"]).summary).toBeUndefined();
  });
});

describe("readTestlogs", () => {
  const ASKPASS = { configuration: "k8-fastbuild", pkg: "packages/tddy-askpass", name: "tddy-askpass-unit", errors: 0 };

  test("names each log's target and takes its verdict from test.xml", () => {
    // Given
    const outputPath = anOutputPathOf({ ...ASKPASS, errors: 1 });

    // When
    const runs = readTestlogs(outputPath);

    // Then
    expect(runs.map(({ target, passed }) => ({ target, passed }))).toEqual([{ target: TARGET, passed: false }]);
  });

  test("reads the tests of every configuration, such as those built for a platform of their own", () => {
    // Given: Bazel keeps the logs of each configuration in a directory of its own
    const outputPath = anOutputPathOf(ASKPASS, {
      configuration: "k8-fastbuild-ST-6019f14eb3f5",
      pkg: "packages/tddy-desktop/src-tauri",
      name: "tddy-desktop-unit",
      errors: 0,
    });

    // When
    const runs = readTestlogs(outputPath);

    // Then
    expect(runs.map(({ target }) => target)).toEqual([TARGET, "//packages/tddy-desktop/src-tauri:tddy-desktop-unit"]);
  });

  test("a run that tested nothing has no targets to report", () => {
    // Given: Bazel creates a configuration's testlogs only when it runs a test
    const outputPath = mkdtempSync(join(tmpdir(), "bazel-out-"));
    mkdirSync(join(outputPath, "k8-fastbuild", "bin"), { recursive: true });

    // When
    const runs = [...readTestlogs(outputPath), ...readTestlogs(join(outputPath, "never-written"))];

    // Then
    expect(runs).toEqual([]);
  });
});
