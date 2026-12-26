import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** `scripts/bundle-desktop.sh` packages a binary Bazel built; it never builds one. */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bundle-desktop.sh");

/** The marker the production target compiles in, and the development target does not. */
const PRODUCTION = "tddy-desktop-mode=production";
const DEVELOPMENT = "tddy-desktop-mode=development";

function aDesktopBinary(mode: string): string {
  const file = join(mkdtempSync(join(tmpdir(), "desktop-binary-")), "tddy-desktop");
  writeFileSync(file, `#!/bin/sh\n# ${mode}\n`);
  chmodSync(file, 0o755);
  return file;
}

function bundle(binary: string, bundles: string) {
  const dir = mkdtempSync(join(tmpdir(), "desktop-bundle-"));
  const cargoLog = join(dir, "cargo-calls");
  writeFileSync(join(dir, "cargo"), `#!/bin/sh\necho "$@" >> '${cargoLog}'\nexit 1\n`);
  chmodSync(join(dir, "cargo"), 0o755);
  const out = join(dir, "bundle");
  const run = spawnSync("bash", [SCRIPT, "--binary", binary, "--bundles", bundles, "--out", out], {
    cwd: ROOT,
    env: { PATH: `${dir}:${process.env.PATH}`, HOME: process.env.HOME },
    encoding: "utf8",
  });
  return { status: run.status, stderr: run.stderr, out, startedCargo: existsSync(cargoLog) };
}

describe("bundle-desktop.sh", () => {
  test.if(process.platform === "linux")("a .deb holds exactly the binary it was given", () => {
    // Given
    const binary = aDesktopBinary(PRODUCTION);

    // When
    const result = bundle(binary, "deb");

    // Then
    expect(result.status).toBe(0);
    const [deb] = readdirSync(join(result.out, "deb")).filter((name) => name.endsWith(".deb"));
    const unpacked = mkdtempSync(join(tmpdir(), "desktop-deb-"));
    spawnSync("dpkg-deb", ["-x", join(result.out, "deb", deb), unpacked]);
    expect(readFileSync(join(unpacked, "usr/bin/tddy-desktop"), "utf8")).toBe(readFileSync(binary, "utf8"));
  });

  test.if(process.platform === "linux")("bundling starts no Rust build", () => {
    // When
    const result = bundle(aDesktopBinary(PRODUCTION), "deb");

    // Then
    expect(result.status).toBe(0);
    expect(result.startedCargo).toBe(false);
  });

  test("a development binary is refused: its window would be blank", () => {
    // When
    const result = bundle(aDesktopBinary(DEVELOPMENT), "deb");

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("development");
    expect(existsSync(result.out)).toBe(false);
  });

  test("a bundle kind nobody defined is refused", () => {
    // When
    const result = bundle(aDesktopBinary(PRODUCTION), "msi");

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("msi");
  });
});
