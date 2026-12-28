import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Every Rust test runs in a process of its own under Bazel: `.bazelrc` puts
 * `//bazel/test_runner` in front of every test, and it acts on the targets the macros of `bazel/rust.bzl` mark. What the
 * runner prints is `bazel/test_runner/tests/process_per_test.rs`'s.
 */

const read = (path: string) => readFileSync(join(import.meta.dir, "..", path), "utf8");
const settings = () => read(".bazelrc").split("\n").filter((line) => /^\S+\s+--run_under/.test(line));

describe("one process per Rust test", () => {
  test("is what every Bazel command is told, so that switching commands keeps Bazel's analysis", () => {
    // `test` and `run` inherit from `build`. An option of `test` alone throws the analysis away at every switch.
    expect(settings()).toEqual(["build --run_under=//bazel/test_runner"]);
  });

  test("holds for every test the macros declare", () => {
    const macro = read("bazel/rust.bzl");
    const declared = macro.split(/^ *rust_test\($/m).slice(1);
    expect(declared.length).toBeGreaterThan(0);
    expect(declared.filter((body) => !/^ *env = (run_env|\{"TDDY_PROCESS_PER_TEST": "1"\}),$/m.test(body.split(/^ *\)$/m)[0]))).toEqual([]);
    expect(macro.split("\n")).toContain('    run_env["TDDY_PROCESS_PER_TEST"] = "1"');
  });
});
