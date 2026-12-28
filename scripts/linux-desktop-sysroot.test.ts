import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { acceptanceLines } from "./fixtures/acceptance-lists";

/**
 * tddy-desktop builds on Linux against a sysroot of its own: pinned Ubuntu 22.04 packages with WebKitGTK
 * 4.1 in them. Everything else keeps the Bullseye sysroot and its older glibc.
 */

type Package = { name: string; version: string; url: string; sha256: string };
type Pins = { distribution: string; packages: { amd64: Package[]; arm64: Package[] } };

const ROOT = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");
const pins = () => JSON.parse(read("bazel/linux-desktop-packages.json")) as Pins;
const namesOf = (packages: Package[]) => packages.map((pkg) => pkg.name).sort();

describe("the desktop sysroot", () => {
  test.each(["amd64", "arm64"] as const)("carries the WebKitGTK stack's development files on %s", (arch) => {
    // When
    const names = namesOf(pins().packages[arch]);

    // Then
    expect(names).toEqual(
      expect.arrayContaining([
        "libgtk-3-dev",
        "libjavascriptcoregtk-4.1-dev",
        "libsoup-3.0-dev",
        "libwebkit2gtk-4.1-dev",
      ]),
    );
  });

  test("pins every package by URL and SHA-256", () => {
    // Given
    const { amd64, arm64 } = pins().packages;

    // When
    const unpinned = [...amd64, ...arm64].filter(
      (pkg) => !pkg.url.startsWith("https://") || !/^[0-9a-f]{64}$/.test(pkg.sha256),
    );

    // Then
    expect(amd64.length).toBeGreaterThan(0);
    expect(unpinned).toEqual([]);
  });

  test("holds the same packages on both architectures", () => {
    // Given
    const { amd64, arm64 } = pins().packages;

    // Then
    expect(amd64.length).toBeGreaterThan(0);
    expect(namesOf(arm64)).toEqual(namesOf(amd64));
  });

  test("has Ubuntu 22.04's glibc, so the bundles start where they start today", () => {
    // When
    const glibc = pins().packages.amd64.find((pkg) => pkg.name === "libc6-dev");

    // Then
    expect(glibc?.version).toStartWith("2.35-");
  });
});

describe("tddy-desktop", () => {
  test("is not incompatible with Linux", () => {
    expect(read("packages/tddy-desktop/src-tauri/BUILD.bazel")).not.toContain("@platforms//:incompatible");
  });

  test("is compiled as every other program and only linked against its own sysroot, so it shares their compiled crates", () => {
    // Given
    const build = read("packages/tddy-desktop/src-tauri/BUILD.bazel").replace(/#.*$/gm, "");

    // When
    const programs = build.match(/^(?:rust_binary|tddy_rust_crate)\([\s\S]*?^\)/gm) ?? [];

    // Then: a platform of its own would compile everything below the program a second time
    expect(programs.length).toBeGreaterThanOrEqual(3);
    for (const program of programs) {
      expect(program).not.toMatch(/^\s+platform = /m);
      expect(program).toContain("_flags = DESKTOP_LINK_FLAGS,");
      expect(program).toContain("= DESKTOP_LINK_FILES,");
    }
  });

  test("is built and tested on every platform, not only on macOS", () => {
    // When
    const directives = acceptanceLines()
      .filter(([, label]) => label.startsWith("//packages/tddy-desktop/src-tauri:"))
      .map(([directive]) => directive);

    // Then
    expect(new Set(directives)).toEqual(new Set(["build", "test"]));
  });
});
