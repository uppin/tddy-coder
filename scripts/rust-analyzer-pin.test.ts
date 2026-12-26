import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { excludedUnder } from "./fixtures/acceptance-lists";

/**
 * The restructuring suites drive a real rust-analyzer. Under Bazel it is a pinned download from the same
 * Rust release as the compiler, so no host needs one installed.
 */

const ROOT = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");
const pins = () => read("bazel/rust_analyzer.bzl");

describe("the pinned rust-analyzer", () => {
  test("is the Rust toolchain's own release", () => {
    // Given
    const toolchain = /versions = \["([\d.]+)"\]/.exec(read("MODULE.bazel"))?.[1];

    // When
    const analyzer = /^RUST_ANALYZER_VERSION = "([^"]*)"/m.exec(pins())?.[1];

    // Then
    expect(analyzer).toBe(toolchain);
  });

  test.each([
    "aarch64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
  ])("is pinned by SHA-256 for %s", (triple) => {
    expect(pins()).toMatch(new RegExp(`"${triple}": "[0-9a-f]{64}"`));
  });

  test("brings the standard library's sources pinned by SHA-256", () => {
    expect(pins()).toMatch(/^RUST_SRC_SHA256 = "[0-9a-f]{64}"$/m);
  });
});

describe("the acceptance lists", () => {
  test("leave out no restructuring suite", () => {
    expect(excludedUnder("packages/tddy-code-restructuring")).toEqual([]);
  });
});
