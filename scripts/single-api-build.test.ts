import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "./real-git";

/**
 * Bazel is the only build of this repository's Rust, so an interface has one form: a crate takes the
 * `:api` of another, or of its own `api/`, as the crate `tddy_<module>_api`. While cargo built the same
 * files, each import had a second form behind a `cfg` flag that only Bazel set.
 */

const ROOT = join(import.meta.dir, "..");
const read = (file: string) => readFileSync(join(ROOT, file), "utf8");
const tracked = (...patterns: string[]) =>
  git(["ls-files", "--", ...patterns], ROOT)
    .split("\n")
    .filter((file) => file && existsSync(join(ROOT, file)));
const holding = (pattern: RegExp, files: string[]) => files.filter((file) => pattern.test(read(file)));

const RUST = tracked("*.rs");
const BUILD_FILES = [".bazelrc", ...tracked("*.bzl", "*.bazel")];

describe("an interface has one form", () => {
  test("no Rust source chooses between a cargo and a Bazel form of an interface", () => {
    expect(RUST.length).toBeGreaterThan(1000);
    expect(holding(/tddy_bazel_api/, RUST)).toEqual([]);
  });

  test("no Rust source silences the warning about an unknown cfg, which would name a leftover", () => {
    expect(holding(/allow\([^)]*unexpected_cfgs/, RUST)).toEqual([]);
  });

  test("no crate compiles an `api/` directory as a module of its own", () => {
    // `api/lib.rs` is the root of the interface's crate and names the file beside it.
    expect(holding(/#\[path = "(?:\.\.\/)+api\//, RUST)).toEqual([]);
  });

  test("Bazel passes Rust code no cfg that tells it which build it is in", () => {
    expect(BUILD_FILES.length).toBeGreaterThan(100);
    expect(holding(/tddy_bazel_api|extra_rustc_flags?=--cfg/, BUILD_FILES)).toEqual([]);
  });
});

describe("the flat-dependencies guide", () => {
  test("shows one form of an interface", () => {
    // When
    const guide = read("docs/dev/guides/flat-dependencies.md");

    // Then
    expect(guide).toContain("pub use tddy_foo_api::api;");
    expect(guide).not.toMatch(/tddy_bazel_api|under Cargo/i);
  });
});
