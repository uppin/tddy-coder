import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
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

/** The QEMU answers every Bazel that gets as far as a test call has made. */
const withQemu = (answers: import("./fixtures/fake-bazel").Answers) => ({
  ...answers,
  prints: { cquery: `${BUILT_QEMU}\n`, ...answers.prints },
  built: { [`${BUILT_QEMU}/bin/qemu-img`]: "", ...answers.built },
});

const aBazelWhoseSuitePasses = (passed: number) =>
  aFakeBazel(withQemu({ prints: { test: `test result: ok. ${passed} passed; 0 failed; 0 ignored\n` } }));

function runSuite(bazel: FakeBazel, args: string[], image: string | undefined = aBaseImage(), platform?: "Linux" | "Darwin") {
  const shimDir = platform ? aPlatform(platform) : undefined;
  const path = shimDir ? `${shimDir}:${process.env.PATH}` : (process.env.PATH as string);
  const run = spawnSync("bash", [SCRIPT, ...args], {
    cwd: ROOT,
    env: { PATH: path, HOME: process.env.HOME, TDDY_CLOUDINIT_BASE_IMAGE: image, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, output: `${run.stdout}${run.stderr}`, path };
}

/** A directory whose `uname` answers `$os`, put first on PATH, so the script sees that platform. */
function aPlatform(os: "Linux" | "Darwin"): string {
  const dir = mkdtempSync(join(tmpdir(), `uname-${os.toLowerCase()}-`));
  writeFileSync(join(dir, "uname"), `#!/bin/sh\necho ${os}\n`);
  chmodSync(join(dir, "uname"), 0o755);
  return dir;
}

/** Where //bazel:qemu's built installation sits, relative to Bazel's execution root. */
const BUILT_QEMU = "bazel-out/k8-fastbuild/bin/bazel/qemu";

/** A fake Bazel that has built //bazel:qemu into its execution root and answers the cquery. */
function aBazelWithQemu(): { bazel: FakeBazel; qemuBinDir: string } {
  const bazel = aFakeBazel(withQemu({}));
  const execroot = readFileSync(`${dirname(bazel.env.TDDY_BAZEL)}/info.out`, "utf8").trim();
  return { bazel, qemuBinDir: join(execroot, BUILT_QEMU, "bin") };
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
  copyFileSync(SCRIPT, join(root, "scripts/bazel-vm-tests.sh"));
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
    const bazel = aFakeBazel(withQemu({ prints: { test: printed } }));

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
    const bazel = aFakeBazel(withQemu({ prints: { test: passes(6) }, exits: { test: 3 } }));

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
    expect(targetsOf(bazel)).toContain(`//packages/tddy-e2e/vm:nonhermetic-test-vm_cgroups_acceptance`);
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

  test("gives the tests Bazel's QEMU first on the caller's PATH, and the image as an absolute path", () => {
    // Given
    const { bazel, qemuBinDir } = aBazelWithQemu();
    const image = aBaseImage();

    // When
    const result = runSuite(bazel, [SUITE], image, "Linux");

    // Then
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=PATH=${qemuBinDir}:${result.path}`);
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=TDDY_CLOUDINIT_BASE_IMAGE=${image}`);
  });
});

describe("bazel-vm-tests.sh, the QEMU it gives the tests", () => {
  test("on macOS none is built and the caller's PATH is kept", () => {
    // Given //bazel:qemu has no macOS binaries
    const bazel = aBazelWhoseSuitePasses(6);

    // When
    const result = runSuite(bazel, [SUITE], aBaseImage(), "Darwin");

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("build")).toEqual([]);
    expect(bazel.callsOf("cquery")).toEqual([]);
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=PATH=${result.path}`);
  });

  test("a QEMU Bazel built without a qemu-img in its bin is an error, not another QEMU", () => {
    // Given a bin directory with something else in it
    const bazel = aFakeBazel({ prints: { cquery: `${BUILT_QEMU}\n` }, built: { [`${BUILT_QEMU}/bin/NOTES`]: "" } });

    // When
    const result = runSuite(bazel, [SUITE], aBaseImage(), "Linux");

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("qemu-img");
  });

  test("a QEMU build with no answer has no silent fallback", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = runSuite(bazel, [SUITE], aBaseImage(), "Linux");

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("//bazel:qemu");
  });

  test("a failing QEMU build fails before any test runs", () => {
    // Given
    const bazel = aFakeBazel({ exits: { build: 1 } });

    // When
    const result = runSuite(bazel, [SUITE], aBaseImage(), "Linux");

    // Then
    expect(result.status).toBe(1);
    expect(result.output).toContain("//bazel:qemu");
    expect(bazel.callsOf("test")).toEqual([]);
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
