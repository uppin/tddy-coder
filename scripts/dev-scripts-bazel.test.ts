import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/** The commands developers type build Rust with Bazel. */

const ROOT = join(import.meta.dir, "..");

/** A shell script without its comment lines. */
const codeOf = (path: string) => readFileSync(join(ROOT, path), "utf8").replace(/^\s*#.*$/gm, "");

const A_CARGO_BUILD = /\bcargo\s+(build|run|test|nextest)\b/;

describe("developer scripts", () => {
  test.each(["test", "verify", "web-dev", "desktop-dev", "run-index-daemon", "snapshot-mode"])(
    "./%s builds nothing with cargo",
    (script) => {
      expect(codeOf(script)).not.toMatch(A_CARGO_BUILD);
    },
  );

  test.each(["test", "verify"])("./%s runs its tests through scripts/bazel-test.sh", (script) => {
    expect(codeOf(script)).toContain("scripts/bazel-test.sh");
  });

  test.each(["web-dev", "desktop-dev", "run-index-daemon"])(
    "./%s stages the binaries it starts through scripts/bazel-bins.sh",
    (script) => {
      expect(codeOf(script)).toContain("scripts/bazel-bins.sh");
    },
  );
});

describe("snapshot mode", () => {
  test("refuses a Bazel build of Rust, as it refuses a cargo one", () => {
    expect(codeOf("snapshot-mode")).toMatch(/wrapper_dir\/bazel/);
  });

  test("counts a changed Bazel file as a Rust change", () => {
    // When
    const paths = /^RUST_PATHS='([^']*)'/m.exec(codeOf("snapshot-mode"))?.[1].split(" ");

    // Then
    expect(paths).toEqual(expect.arrayContaining(["MODULE.bazel", "BUILD.bazel", "*.bzl"]));
  });
});
