import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { excludedUnder } from "./fixtures/acceptance-lists";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** The suites that boot a guest run through Bazel, and a run that booted nothing is a failure. */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-vm-tests.sh");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

const SUITE = "vm_boot_control_acceptance";

function aBaseImage(): string {
  const image = join(mkdtempSync(join(tmpdir(), "vm-image-")), "debian-12.qcow2");
  writeFileSync(image, "an image");
  return image;
}

const aBazelWhoseSuitePasses = (passed: number) =>
  aFakeBazel({ prints: { test: `test result: ok. ${passed} passed; 0 failed; 0 ignored\n` } });

function runSuite(bazel: FakeBazel, args: string[], image: string | undefined = aBaseImage()) {
  const run = spawnSync("bash", [SCRIPT, ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, TDDY_CLOUDINIT_BASE_IMAGE: image, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, output: `${run.stdout}${run.stderr}` };
}

const passes = (passed: number) => `test result: ok. ${passed} passed; 0 failed; 0 ignored\n`;

/** The test targets a `bazel test` call names. */
const targetsOf = (bazel: FakeBazel) => bazel.callsOf("test").flat().filter((arg) => arg.startsWith("//"));

/** A repository holding the script and one listed `qemu` target, whose test file is `source`. */
function aRepositoryWithOneQemuTarget(source: string): string {
  const root = mkdtempSync(join(tmpdir(), "vm-repository-"));
  for (const dir of ["scripts", "bazel/acceptance", "packages/tddy-probe/tests"]) {
    mkdirSync(join(root, dir), { recursive: true });
  }
  for (const file of ["scripts/bazel-vm-tests.sh", "scripts/bazel-run.sh", ".bazelversion"]) {
    copyFileSync(join(ROOT, file), join(root, file));
  }
  writeFileSync(join(root, "bazel/acceptance/probe.txt"), "qemu-test //packages/tddy-probe:nonhermetic-test-probe\n");
  writeFileSync(join(root, "packages/tddy-probe/tests/probe.rs"), source);
  return root;
}

/** A shell script without its comment lines. */
const codeOf = (script: string) => script.replace(/^\s*#.*$/gm, "");
const A_CARGO_BUILD = /\bcargo\s+(build|run|test)\b/;

describe("bazel-vm-tests.sh", () => {
  test("runs the suite's ignored tests, one at a time, with their output streamed", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    const result = runSuite(bazel, [SUITE]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("test")).toEqual([
      expect.arrayContaining([
        "--config=qemu",
        "--test_arg=--ignored",
        "--test_arg=--test-threads=1",
        "--local_test_jobs=1",
        "--test_output=streamed",
        expect.stringMatching(new RegExp(`:nonhermetic-test-${SUITE}$`)),
      ]),
    ]);
  });

  test("tells the test kit where the repository is, because Bazel compiled another path in", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    runSuite(bazel, [SUITE]);

    // Then
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=TDDY_VM_REPO_ROOT=${ROOT}`);
  });

  test("a run with fewer passes than expected fails and shows both counts", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(0);

    // When
    const result = runSuite(bazel, [SUITE, "--expect", "6"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toMatch(/expected 6[^\n]*\b0\b/i);
  });

  test("a wrong count says where the expected number is written", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(7);

    // When
    const result = runSuite(bazel, [SUITE, "--expect", "6"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("`expected_passing` in .github/workflows/vm-tests.yml");
  });

  test("a suite nobody listed is refused before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = runSuite(bazel, ["vm_teleport_acceptance"]);

    // Then
    expect(result.status).toBe(2);
    expect(result.output).toContain("vm_teleport_acceptance");
    expect(bazel.calls()).toEqual([]);
  });

  test("a missing base image fails before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = runSuite(bazel, [SUITE], "/nowhere/debian-12.qcow2");

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("/nowhere/debian-12.qcow2");
    expect(bazel.calls()).toEqual([]);
  });
});

describe("bazel-vm-tests.sh, a run that proved nothing", () => {
  test.each([
    ["runs no test", passes(0), "no test passed"],
    ["prints a cached result", `//packages/x:y (cached) PASSED in 0.1s\n${passes(6)}`, "cached"],
    ["says a test is skipping", `skipping production test: no image\n${passes(6)}`, "skipping"],
    ["reports no result at all", "PASSED\n", "no test passed"],
  ])("fails when Bazel %s", (_, printed, complaint) => {
    // Given
    const bazel = aFakeBazel({ prints: { test: printed } });

    // When
    const result = runSuite(bazel, [SUITE]);

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain(complaint);
  });

  test("asks Bazel for no colour, which would hide a cached result from the check", () => {
    // Given the `ci` config turns colour on
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    runSuite(bazel, [SUITE]);

    // Then
    expect(bazel.callsOf("test").flat()).toContain("--color=no");
  });

  test("refuses a listed target whose source shows no test, which neither set would run", () => {
    // Given
    const bazel = aFakeBazel();
    const root = aRepositoryWithOneQemuTarget("#[rstest]\nfn boots() {}\n");

    // When
    const run = spawnSync("bash", [join(root, "scripts/bazel-vm-tests.sh"), "--qemu-img"], {
      env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
      encoding: "utf8",
    });

    // Then
    expect(run.status).toBe(1);
    expect(run.stderr).toContain("//packages/tddy-probe:nonhermetic-test-probe: no #[test]");
    expect(bazel.calls()).toEqual([]);
  });

  test("fails when a suite of the whole set reported no result", () => {
    // Given one result for ten suites
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    const result = runSuite(bazel, ["--all"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("1 reported a result");
  });

  test("fails when Bazel fails, whatever was printed", () => {
    // Given
    const bazel = aFakeBazel({ prints: { test: passes(6) }, exits: { test: 3 } });

    // When
    const result = runSuite(bazel, [SUITE, "--expect", "6"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("exit 3");
  });

  test("an expected count that is no number is refused", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = runSuite(bazel, [SUITE, "--expect", "all"]);

    // Then
    expect(result.status).toBe(2);
    expect(bazel.calls()).toEqual([]);
  });
});

describe("bazel-vm-tests.sh, which targets it runs", () => {
  test("every suite with --all, each with its ignored tests", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    runSuite(bazel, ["--all"]);

    // Then
    expect(targetsOf(bazel)).toContain(`//packages/tddy-e2e:nonhermetic-test-vm_cgroups_acceptance`);
    expect(targetsOf(bazel)).not.toContain("//packages/tddy-vm:nonhermetic-test-library_unit");
    expect(bazel.callsOf("test").flat()).toContain("--test_arg=--ignored");
  });

  test("the qemu-img targets with --qemu-img, which boot nothing and need no image", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    runSuite(bazel, ["--qemu-img"], "");

    // Then
    expect(targetsOf(bazel)).toContain("//packages/tddy-vm:nonhermetic-test-library_unit");
    expect(targetsOf(bazel)).toContain("//packages/tddy-vm-testkit:nonhermetic-test-vm_library_acceptance");
    expect(targetsOf(bazel)).not.toContain(`//packages/tddy-vm-testkit:nonhermetic-test-${SUITE}`);
    expect(bazel.callsOf("test").flat()).not.toContain("--test_arg=--ignored");
  });

  test("gives the tests this shell's PATH and the image as an absolute path", () => {
    // Given
    const bazel = aBazelWhoseSuitePasses(6);
    const image = aBaseImage();

    // When
    runSuite(bazel, [SUITE], image);

    // Then
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=PATH=${process.env.PATH}`);
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=TDDY_CLOUDINIT_BASE_IMAGE=${image}`);
  });
});

describe("whoever runs the VM suites", () => {
  test.each([".github/workflows/vm-tests.yml", "vm-tests", "run-vm-testkit"])(
    "%s runs them through scripts/bazel-vm-tests.sh and builds nothing with cargo",
    (path) => {
      // When
      const code = codeOf(read(path));

      // Then
      expect(code).toContain("scripts/bazel-vm-tests.sh");
      expect(code).not.toMatch(A_CARGO_BUILD);
    },
  );

  test("no VM suite is left out of Bazel", () => {
    expect(excludedUnder("packages/tddy-vm", "packages/tddy-vm-testkit")).toEqual([]);
  });

  test("the builder guest builds once, with ./release", () => {
    // When
    const commands = read("packages/tddy-vm-testkit/src/recipes.rs");
    const builder = read("packages/tddy-vm-testkit/src/builder_vm.rs");

    // Then
    expect(commands).toContain("&& ./release");
    expect(`${commands}${builder}`).not.toContain("cargo build");
  });
});
