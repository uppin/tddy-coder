import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** `scripts/check-portable-binary.sh` refuses a release binary that would not start on another Linux. */

const SCRIPT = join(import.meta.dir, "check-portable-binary.sh");

type Elf = { loader?: string | null; rpath?: string; needed?: string; glibc?: string[] };

/** What `readelf` prints about a binary, trimmed to what the check reads. */
const readelfOf = ({ loader = "/lib64/ld-linux-x86-64.so.2", rpath, needed = "libc.so.6", glibc = ["2.17"] }: Elf) =>
  [
    ...(loader === null ? [] : [`      [Requesting program interpreter: ${loader}]`]),
    ` 0x0000000000000001 (NEEDED)             Shared library: [${needed}]`,
    ...(rpath === undefined ? [] : [` 0x000000000000001d (RUNPATH)            Library runpath: [${rpath}]`]),
    ...glibc.map((version, i) => `  0x00${i}0:   Name: GLIBC_${version}  Flags: none  Version: ${i + 2}`),
    "",
  ].join("\n");

/** Runs the script with the given arguments and PATH. */
function script(args: string[], path: string) {
  const run = spawnSync(Bun.which("bash")!, [SCRIPT, ...args], { env: { PATH: path }, encoding: "utf8" });
  return { status: run.status, stdout: run.stdout.trim(), stderr: run.stderr };
}

/** Runs the check on `binaries`, with a `readelf` that answers from the descriptions given. */
function check(binaries: Record<string, Elf>, glibcMax = "2.35") {
  const dir = mkdtempSync(join(tmpdir(), "portable-"));
  const files = Object.entries(binaries).map(([name, elf]) => {
    writeFileSync(join(dir, name), "");
    writeFileSync(join(dir, `${name}.readelf`), readelfOf(elf));
    return join(dir, name);
  });
  // Like the real one, it fails on a file it has nothing to say about.
  writeFileSync(join(dir, "readelf"), '#!/bin/bash\nexec cat "${@: -1}.readelf"\n');
  chmodSync(join(dir, "readelf"), 0o755);

  return script(["--glibc-max", glibcMax, ...files], `${dir}:${process.env.PATH}`);
}

describe("check-portable-binary.sh", () => {
  test("accepts binaries with the system loader and prints the highest glibc they need", () => {
    // When
    const result = check({
      "tddy-askpass": { glibc: ["2.2.5", "2.18"] },
      "tddy-tools": { glibc: ["2.9", "2.25"] },
    });

    // Then
    expect(result.status).toBe(0);
    expect(result.stdout).toBe("2.25");
  });

  test("refuses a loader from the nix store", () => {
    // When
    const result = check({ "tddy-coder": { loader: "/nix/store/abc-glibc-2.40/lib/ld-linux-x86-64.so.2" } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: .*\/nix\/store/);
  });

  test("refuses a library search path of its own", () => {
    // When
    const result = check({ "tddy-coder": { rpath: "/opt/build/lib" } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: .*\/opt\/build\/lib/);
  });

  test("refuses a glibc newer than the oldest system supported, comparing versions as numbers", () => {
    // When
    const result = check({ "tddy-coder": { glibc: ["2.9", "2.38"] }, "tddy-tools": { glibc: ["2.9"] } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: .*2\.38/);
    expect(result.stderr).not.toContain("tddy-tools");
  });

  test("reports every faulty binary, not only the first", () => {
    // When
    const result = check({ "tddy-coder": { rpath: "/a" }, "tddy-tools": { rpath: "/b" } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("tddy-coder");
    expect(result.stderr).toContain("tddy-tools");
  });

  test("accepts the system loader of an arm64 binary", () => {
    // When
    const result = check({ "tddy-coder": { loader: "/lib/ld-linux-aarch64.so.1" } });

    // Then
    expect(result.status).toBe(0);
  });

  test("accepts a binary that needs exactly the newest glibc allowed", () => {
    // When
    const result = check({ "tddy-coder": { glibc: ["2.31"] } }, "2.31");

    // Then
    expect(result.status).toBe(0);
    expect(result.stdout).toBe("2.31");
  });

  test("refuses a glibc version that is not a number, which only a newer glibc provides", () => {
    // When
    const result = check({ "tddy-coder": { glibc: ["2.17", "ABI_DT_RELR"] } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: .*GLIBC_ABI_DT_RELR/);
  });

  test("refuses a library named by its path", () => {
    // When
    const result = check({ "tddy-coder": { needed: "/nix/store/abc-openssl/lib/libssl.so.3" } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: .*\/nix\/store\/abc-openssl/);
  });

  test("refuses a file without a program interpreter rather than finding nothing wrong with it", () => {
    // When
    const result = check({ "tddy-coder": { loader: null } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: no program interpreter/);
  });

  test("refuses a binary with no glibc version to measure", () => {
    // When
    const result = check({ "tddy-coder": { glibc: [] } });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tddy-coder: no versioned glibc symbol/);
  });

  test("refuses a file readelf cannot read, and names a path that matched no file", () => {
    // Given
    const dir = mkdtempSync(join(tmpdir(), "portable-"));
    writeFileSync(join(dir, "notes.txt"), "not an ELF file\n");

    // When
    const result = script(
      ["--glibc-max", "2.31", join(dir, "notes.txt"), join(dir, "tddy-*")],
      process.env.PATH!,
    );

    // Then
    expect(result.status).toBe(1);
    expect(result.stdout).toBe("");
    expect(result.stderr).toMatch(/notes\.txt: readelf cannot read it/);
    expect(result.stderr).toMatch(/tddy-\*: no such file/);
  });

  test("fails without readelf", () => {
    // Given
    const emptyPath = mkdtempSync(join(tmpdir(), "portable-"));

    // When
    const result = script(["--glibc-max", "2.31", SCRIPT], emptyPath);

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("readelf not found");
  });

  test.each([
    ["no arguments", []],
    ["no binary", ["--glibc-max", "2.31"]],
    ["no glibc ceiling", [SCRIPT]],
    ["a ceiling that is no version", ["--glibc-max", "new", SCRIPT]],
    ["an option it does not know", ["--glibc-max", "2.31", "--quiet", SCRIPT]],
  ])("refuses to run with %s", (_, args) => {
    // When
    const result = script(args, process.env.PATH!);

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("usage:");
  });
});
