import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type BuildEvent, discardTested, lintPasses, testsPass, verdictOf } from "./bazel-changed";
import { aFakeBazel } from "./fixtures/fake-bazel";

/** `scripts/bazel-changed.ts` builds the changed Rust code, then tests and lints it in one Bazel command. */

const TEST = "//packages/core:test-shape";
const OTHER_TEST = "//packages/core:core-unit";
const LIBRARY = "//packages/core:core";

const tested = (label: string, overallStatus: string): BuildEvent => ({ id: { testSummary: { label } }, testSummary: { overallStatus } });
/** Bazel leaves `success` out of the event of a failed action. */
const failedAction = (label: string, type: string): BuildEvent => ({ id: { actionCompleted: { label } }, action: { type } });
const skipped = (label: string): BuildEvent => ({ id: { targetCompleted: { label } }, aborted: { reason: "SKIPPED" } });
const finished = (code: number): BuildEvent => ({ id: {}, finished: { exitCode: code === 0 ? { name: "SUCCESS" } : { name: "X", code } } });

/** Which of the two checks pass. */
const outcomeOf = (events: BuildEvent[], expected: string[]) => {
  const verdict = verdictOf(events, expected);
  return { tests: testsPass(verdict), lint: lintPasses(verdict) };
};

describe("telling the tests from the lint in one Bazel run", () => {
  test("both pass when every test passed and nothing failed", () => {
    expect(outcomeOf([tested(TEST, "PASSED"), finished(0)], [TEST])).toEqual({ tests: true, lint: true });
  });

  test.each(["Clippy", "Rustfmt"])("a %s finding fails the lint alone", (type) => {
    expect(outcomeOf([failedAction(TEST, type), tested(TEST, "PASSED"), finished(1)], [TEST])).toEqual({ tests: true, lint: false });
  });

  test.each(["FAILED", "TIMEOUT"])("a test that ended %s fails the tests alone", (status) => {
    expect(outcomeOf([tested(TEST, status), finished(3)], [TEST])).toEqual({ tests: false, lint: true });
  });

  test("a finding and a failed test fail both, and each is named", () => {
    // When
    const verdict = verdictOf([failedAction(LIBRARY, "Clippy"), tested(TEST, "FAILED"), tested(OTHER_TEST, "PASSED"), finished(1)], [TEST, OTHER_TEST]);

    // Then
    expect(verdict).toMatchObject({ ran: 2, failedTests: [TEST], lintFindings: [LIBRARY], other: [] });
  });

  test("code that does not compile fails both", () => {
    expect(outcomeOf([failedAction(LIBRARY, "Rustc"), tested(TEST, "NO_STATUS"), finished(1)], [TEST])).toEqual({ tests: false, lint: false });
  });

  test("a test without a result fails the tests", () => {
    expect(outcomeOf([tested(TEST, "PASSED"), finished(0)], [TEST, OTHER_TEST])).toEqual({ tests: false, lint: true });
  });

  test("a test for another platform is left out, not missing", () => {
    // When
    const verdict = verdictOf([skipped(TEST), finished(4)], [TEST]);

    // Then
    expect(verdict.skippedTests).toEqual([TEST]);
    expect(testsPass(verdict)).toBe(true);
  });

  test("a run with nothing to test passes, though Bazel exits 4", () => {
    expect(outcomeOf([finished(4)], [])).toEqual({ tests: true, lint: true });
  });

  test.each([
    ["never finished", [tested(TEST, "PASSED")]],
    ["failed without saying what", [tested(TEST, "PASSED"), finished(1)]],
    ["crashed", [tested(TEST, "PASSED"), finished(37)]],
  ])("a run that %s fails both", (_, events) => {
    expect(outcomeOf(events, [TEST])).toEqual({ tests: false, lint: false });
  });
});

describe("discarding the programs of finished tests", () => {
  const aRun = () => {
    const dir = mkdtempSync(join(tmpdir(), "tested-"));
    const events = join(dir, "events.json");
    const program = (label: string) => join(dir, "bin", label.slice(2).replace(":", "/"));
    mkdirSync(join(dir, "bin/packages/core"), { recursive: true });
    for (const label of [TEST, OTHER_TEST, LIBRARY]) writeFileSync(program(label), "12345");
    const discard = discardTested(events, join(dir, "bin"), [TEST, OTHER_TEST]);
    const report = (text: string) => {
      appendFileSync(events, text);
      discard.poll();
    };
    return { discard, report, left: () => [TEST, OTHER_TEST, LIBRARY].filter((label) => existsSync(program(label))) };
  };
  const line = (event: BuildEvent) => `${JSON.stringify(event)}\n`;

  test("a program goes once its test is done, passed or failed, and the others stay", () => {
    // Given
    const bazel = aRun();
    bazel.discard.poll(); // before Bazel wrote anything

    // When
    bazel.report(line(tested(TEST, "FAILED")));

    // Then
    expect(bazel.left()).toEqual([OTHER_TEST, LIBRARY]);
    expect(bazel.discard.total).toEqual({ programs: 1, bytes: 5 });
  });

  test("an event that Bazel has half written counts once it is whole", () => {
    // Given
    const bazel = aRun();
    const event = line(tested(TEST, "PASSED"));

    // When
    bazel.report(event.slice(0, 20));
    const before = bazel.left();
    bazel.report(event.slice(20));

    // Then
    expect(before).toContain(TEST);
    expect(bazel.left()).not.toContain(TEST);
  });

  test("only a test's own program goes", () => {
    // Given
    const bazel = aRun();

    // When
    bazel.report(line(tested(LIBRARY, "PASSED")) + line(skipped(TEST)));

    // Then
    expect(bazel.left()).toEqual([TEST, OTHER_TEST, LIBRARY]);
  });
});

describe("bazel-changed.ts", () => {
  const aSelection = (lists: { build: string[]; check: string[]; tests: string[] }) => {
    const dir = mkdtempSync(join(tmpdir(), "changed-"));
    for (const [name, labels] of Object.entries(lists)) writeFileSync(join(dir, `${name}.txt`), labels.map((label) => `${label}\n`).join(""));
    return dir;
  };
  const run = (command: string, selection: string, env: Record<string, string>) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [join(import.meta.dir, "bazel-changed.ts"), command, "--selection", selection], {
      env: { PATH: process.env.PATH, HOME: process.env.HOME, ...env },
      encoding: "utf8",
    });
    return { status, stdout, stderr };
  };
  const selection = aSelection({ build: [LIBRARY, TEST], check: [LIBRARY, TEST], tests: [TEST] });

  test("builds what the lint and the tests of the selection need, and no program, before anything is tested", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = run("build", selection, bazel.env);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls().map((call) => call[0])).toEqual(["build"]);
    expect(bazel.calls()[0]).toEqual(
      expect.arrayContaining([
        "--aspects=//bazel:lint_prerequisites.bzl%lint_prerequisites",
        "--output_groups=lint_prerequisites",
        `--target_pattern_file=${join(selection, "build.txt")}`,
      ]),
    );
  });

  test("a build that fails fails", () => {
    expect(run("build", selection, aFakeBazel({ exits: { build: 1 } }).env).status).toBe(1);
  });

  test("tests and lints in one Bazel command, without the end-to-end tests and those that need the host", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    run("check", selection, bazel.env);

    // Then
    const [call, ...others] = bazel.callsOf("test");
    expect(others).toEqual([]);
    expect(call).toEqual(
      expect.arrayContaining(["--config=lint", "--config=format", "--keep_going", "--test_tag_filters=-external,-e2e", `--target_pattern_file=${join(selection, "check.txt")}`]),
    );
  });

  test("a Bazel that leaves no events fails both checks and says so to the workflow", () => {
    // When
    const result = run("check", selection, aFakeBazel().env);

    // Then
    expect(result.status).toBe(1);
    expect(result.stdout).toBe("tests=failure\nlint=failure\n");
    expect(result.stderr).toContain("the lint did not reject its canaries");
  });

  test("a missing selection is an error, not an empty one", () => {
    expect(run("build", "/nonexistent", aFakeBazel().env).status).not.toBe(0);
  });
});

describe("the e2e tag", () => {
  test("the macro gives it to the tests of tddy-e2e and to those whose file name says e2e", () => {
    // When
    const macro = readFileSync(join(import.meta.dir, "..", "bazel/rust.bzl"), "utf8");

    // Then
    expect(macro).toContain('return ["e2e"] if native.package_name() == "packages/tddy-e2e" or "e2e" in stem.split("_") else []');
    expect(macro).toContain("**_with_tags(per_test_attrs.get(test_src, {}), _e2e_tags(stem))");
  });
});
