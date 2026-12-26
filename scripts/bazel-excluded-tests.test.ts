import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { excludedUnder } from "./fixtures/acceptance-lists";

/**
 * Tests that need no host capability run under Bazel. What kept these out was a binary nobody declared,
 * a fixture that belongs to a web package, or a git stub that has since learned what they need.
 */

const ROOT = join(import.meta.dir, "..");

describe("the acceptance lists", () => {
  test("leave out no git worktree test", () => {
    expect(
      excludedUnder(
        "packages/tddy-subagent-worktree",
        "packages/tddy-session-worktree",
        "packages/tddy-integration-tests",
      ),
    ).toEqual([]);
  });

  test("leave out no tool-engine test that reads a web package's fixture", () => {
    expect(
      excludedUnder(
        "packages/tddy-tool-engine/tests/start_session_args_parity.rs",
        "packages/tddy-tool-engine/tests/work_queue_vocabulary.rs",
        "packages/tddy-tool-engine/tests/worktree_tools_parity.rs",
      ),
    ).toEqual([]);
  });

  test("leave out no sandbox test that needs only a declared binary", () => {
    expect(
      excludedUnder("packages/tddy-sandbox/tests", "packages/tddy-sandbox-testkit/tests"),
    ).toEqual([]);
  });
});

describe("the web packages", () => {
  test.each(["tddy-web", "tddy-session-create-web", "tddy-workqueue-web"])(
    "%s gives its fixtures to the Rust tests that read them",
    (pkg) => {
      expect(existsSync(join(ROOT, "packages", pkg, "BUILD.bazel"))).toBe(true);
    },
  );
});

describe("the names from before the work queue", () => {
  // `tddy-tool-engine`'s `work_queue_vocabulary` asserts these directories are absent. Under Bazel it sees
  // only the packages with no BUILD.bazel of their own, so one that came back with one would pass it.
  test.each(["tddy-pr-stack", "tddy-prstack-web"])("%s is not a package of the checkout", (pkg) => {
    expect(existsSync(join(ROOT, "packages", pkg))).toBe(false);
  });
});

describe("tddy-session-activity", () => {
  test("skips no in-crate test under Bazel", () => {
    // When
    const build = readFileSync(join(ROOT, "packages", "tddy-session-activity", "BUILD.bazel"), "utf8");

    // Then
    expect(build).not.toContain("unit_test_skips");
  });
});
