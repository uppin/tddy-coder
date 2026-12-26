import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** `scripts/check-portable-binary.sh` refuses a release binary that would not start on another Linux. */

const SCRIPT = join(import.meta.dir, "check-portable-binary.sh");

type Elf = { loader?: string; rpath?: string; glibc?: string[] };

/** What `readelf` prints about a binary, trimmed to what the check reads. */
const readelfOf = ({ loader = "/lib64/ld-linux-x86-64.so.2", rpath, glibc = ["2.17"] }: Elf) =>
  [
    `      [Requesting program interpreter: ${loader}]`,
    " 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]",
    ...(rpath === undefined ? [] : [` 0x000000000000001d (RUNPATH)            Library runpath: [${rpath}]`]),
    ...glibc.map((version, i) => `  0x00${i}0:   Name: GLIBC_${version}  Flags: none  Version: ${i + 2}`),
    "",
  ].join("\n");

/** Runs the check on `binaries`, with a `readelf` that answers from the descriptions given. */
function check(binaries: Record<string, Elf>, glibcMax = "2.35") {
  const dir = mkdtempSync(join(tmpdir(), "portable-"));
  const files = Object.entries(binaries).map(([name, elf]) => {
    writeFileSync(join(dir, name), "");
    writeFileSync(join(dir, `${name}.readelf`), readelfOf(elf));
    return join(dir, name);
  });
  writeFileSync(join(dir, "readelf"), '#!/bin/bash\ncat "${@: -1}.readelf"\n');
  chmodSync(join(dir, "readelf"), 0o755);

  const run = spawnSync("bash", [SCRIPT, "--glibc-max", glibcMax, ...files], {
    env: { PATH: `${dir}:${process.env.PATH}` },
    encoding: "utf8",
  });
  return { status: run.status, stdout: run.stdout.trim(), stderr: run.stderr };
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
});
