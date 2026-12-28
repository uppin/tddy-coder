import { afterEach, describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** `scripts/bazel-test.sh` keeps cargo's arguments, so `./test -p <package>` still means what it did. */

const ROOT = join(import.meta.dir, "..");
const RESULT = join(ROOT, ".verify-result.txt");

afterEach(() => rmSync(RESULT, { force: true }));

function run(script: string, args: string[], bazel: FakeBazel = aFakeBazel()) {
  const result = spawnSync("bash", [join(import.meta.dir, script), ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

const aBazelRunning = (passed: number) =>
  aFakeBazel({ prints: { test: `test result: ok. ${passed} passed; 0 failed; 0 ignored\n` } });

describe("bazel-package.sh", () => {
  test("maps Cargo packages to Bazel packages, in the order asked", () => {
    // When
    const result = run("bazel-package.sh", ["tddy-ios-emulator-whole", "tddy-coder-cli"]);

    // Then
    expect(result.status).toBe(0);
    expect(result.stdout).toBe("//packages/tddy-ios-emulator/whole\n//packages/tddy-coder-cli\n");
  });

  test("refuses a package no manifest declares", () => {
    // When
    const result = run("bazel-package.sh", ["tddy-nonesuch"]);

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("tddy-nonesuch");
  });

  test("reads past a bracket in a comment of the members list", () => {
    // Given
    const checkout = mkdtempSync(join(tmpdir(), "bazel-package-"));
    mkdirSync(join(checkout, "scripts"));
    mkdirSync(join(checkout, "packages", "last"), { recursive: true });
    copyFileSync(join(import.meta.dir, "bazel-package.sh"), join(checkout, "scripts", "bazel-package.sh"));
    writeFileSync(join(checkout, "Cargo.toml"), '[workspace]\nmembers = [\n    # [excluded]\n    "packages/last",\n]\n');
    writeFileSync(join(checkout, "packages", "last", "Cargo.toml"), '[package]\nname = "the-last"\n');

    // When
    const result = spawnSync("bash", [join(checkout, "scripts", "bazel-package.sh"), "the-last"], { encoding: "utf8" });
    rmSync(checkout, { recursive: true, force: true });

    // Then
    expect(result.stdout).toBe("//packages/last\n");
  });
});

describe("bazel-test.sh", () => {
  test("-p runs every test of each package, in one Bazel call", () => {
    // Given
    const bazel = aBazelRunning(12);

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-core", "-p", "tddy-fs"], bazel);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("test")).toEqual([
      expect.arrayContaining(["//packages/tddy-core:all", "//packages/tddy-fs:all"]),
    ]);
  });

  test("leaves out the tests that need a host capability", () => {
    // Given
    const bazel = aBazelRunning(12);

    // When
    run("bazel-test.sh", ["-p", "tddy-supervisor"], bazel);

    // Then
    expect(bazel.callsOf("test").flat()).toContain("--test_tag_filters=-nonhermetic,-web");
  });

  test("--test runs one integration test of the package", () => {
    // Given
    const bazel = aBazelRunning(3);

    // When
    run("bazel-test.sh", ["-p", "tddy-fs", "--test", "disk_fs"], bazel);

    // Then
    expect(bazel.callsOf("test").flat()).toContain("//packages/tddy-fs:test-disk_fs");
    expect(bazel.callsOf("test").flat()).not.toContain("//packages/tddy-fs:all");
  });

  test("a name after -- picks tests by name", () => {
    // Given
    const bazel = aBazelRunning(1);

    // When
    run("bazel-test.sh", ["-p", "tddy-core", "--", "parses_a_plan"], bazel);

    // Then
    expect(bazel.callsOf("test").flat()).toContain("--test_arg=parses_a_plan");
  });

  test("a name that matches no test fails", () => {
    // Given
    const bazel = aBazelRunning(0);

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-core", "--", "parses_a_plam"], bazel);

    // Then
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain("parses_a_plam");
  });

  test("a name that matches only an ignored test is a match", () => {
    // Given
    const bazel = aFakeBazel({ prints: { test: "test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured\n" } });

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-core", "--", "an_ignored_test"], bazel);

    // Then
    expect(result.status).toBe(0);
  });

  test("a name that matches nothing says which tests are not in the run", () => {
    // Given
    const bazel = aBazelRunning(0);

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-vm", "--", "a_test_that_needs_qemu"], bazel);

    // Then
    expect(result.stderr).toContain("host capability");
  });

  test("--test naming a test that needs a host capability says how to run it", () => {
    // Given
    const bazel = aFakeBazel({
      prints: {
        test: "ERROR: no such target '//packages/tddy-vm:test-library_unit': not declared in package\n",
        query: 'rust_test(\n  name = "nonhermetic-test-library_unit",\n  tags = ["external", "no-sandbox", "nonhermetic", "qemu"],\n)\n',
      },
      exits: { test: 1 },
    });

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-vm", "--test", "library_unit"], bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("--config=qemu //packages/tddy-vm:nonhermetic-test-library_unit");
  });

  test("--test naming a test Bazel does not build says so", () => {
    // Given
    const bazel = aFakeBazel({
      prints: { test: "ERROR: no such target '//packages/tddy-vm:test-library_unit': not declared in package\n" },
      exits: { test: 1, query: 7 },
    });

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-vm", "--test", "library_unit"], bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("excluded_tests");
  });

  test("a package no manifest declares is refused before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-nonesuch"], bazel);

    // Then
    expect(result.status).toBe(2);
    expect(bazel.calls()).toEqual([]);
  });

  test("returns Bazel's status and writes what it printed to .verify-result.txt", () => {
    // Given
    const bazel = aFakeBazel({ prints: { test: "test a_test ... FAILED\n" }, exits: { test: 3 } });

    // When
    const result = run("bazel-test.sh", ["-p", "tddy-core"], bazel);

    // Then
    expect(result.status).toBe(3);
    expect(existsSync(RESULT) && readFileSync(RESULT, "utf8")).toContain("a_test ... FAILED");
  });
});
