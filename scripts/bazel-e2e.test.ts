import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** The e2e rigs, built apart from the program they start and later run against it: `scripts/bazel-e2e.sh build` and `test`. */

const ROOT = join(import.meta.dir, "..");
const PROGRAM = "//packages/tddy-coder-cli:bin-tddy-coder";
const GIT_STUB = "//packages/tddy-git-stub:bin-tddy-git-stub";
const STARTS_IT = "//packages/tddy-e2e/coder:test-own_terminal";
const STARTS_NOTHING = "//packages/tddy-e2e/screen:test-resize_encoding";

/** What the script asks Bazel for: the tests tagged `e2e`, by whether they start the program. */
const TAGGED = 'let e2e = attr(tags, "\\be2e\\b", tests(//packages/...)) in $e2e';
const STARTERS = `${TAGGED} intersect rdeps($e2e, ${PROGRAM})`;
const OTHERS = `${TAGGED} except rdeps($e2e, ${PROGRAM})`;
const BOTH_KINDS = { [STARTERS]: STARTS_IT, [OTHERS]: STARTS_NOTHING };

/** Bazel builds what a named target needs only when it runs, its runfiles, through this output group. */
const WITHOUT_RUNFILES = "--output_groups=-_hidden_top_level_INTERNAL_";

function run(bazel: FakeBazel, ...args: string[]) {
  const { status, stderr } = spawnSync("bash", [join(import.meta.dir, "bazel-e2e.sh"), ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status, stderr };
}

describe("bazel-e2e.sh build", () => {
  test("builds every test tagged `e2e`, and the git stand-in they start, the way the release binaries are built", () => {
    // Given
    const bazel = aFakeBazel({ says: BOTH_KINDS });

    // When
    const { status } = run(bazel, "build");

    // Then
    const builds = bazel.callsOf("build");
    expect(status).toBe(0);
    expect(builds.flat()).toEqual(expect.arrayContaining([STARTS_IT, STARTS_NOTHING, GIT_STUB]));
    expect(builds.map((call) => call.join(" ").includes("-c opt "))).toEqual([true, true]);
  });

  test("leaves the program under test to `Release build`: of the rigs that start it, no runfiles are built", () => {
    // Given
    const bazel = aFakeBazel({ says: BOTH_KINDS });

    // When
    run(bazel, "build");

    // Then
    expect(bazel.callsOf("build").find((call) => call.includes(STARTS_IT))).toContain(WITHOUT_RUNFILES);
    expect(bazel.callsOf("build").flat()).not.toContain(PROGRAM);
  });

  test("builds the other rigs whole, and with them what Bazel runs every test with", () => {
    // Given
    const bazel = aFakeBazel({ says: BOTH_KINDS });

    // When
    run(bazel, "build");

    // Then
    expect(bazel.callsOf("build").filter((call) => !call.includes(WITHOUT_RUNFILES))).toEqual([["build", "-c", "opt", STARTS_NOTHING]]);
  });

  test.each([
    ["no tagged test starts the program", { says: { [OTHERS]: STARTS_NOTHING } }],
    ["every tagged test starts the program", { says: { [STARTERS]: STARTS_IT } }],
    ["the query fails", { says: BOTH_KINDS, exits: { query: 7 } }],
  ])("%s: fails and builds nothing", (_, answers) => {
    // Given
    const bazel = aFakeBazel(answers);

    // When
    const { status } = run(bazel, "build");

    // Then
    expect(status).not.toBe(0);
    expect(bazel.callsOf("build")).toEqual([]);
  });

  test("a failed build fails", () => {
    const statuses = [STARTS_IT, STARTS_NOTHING].map((label) => run(aFakeBazel({ says: BOTH_KINDS, failing: [label] }), "build").status);

    expect(statuses).toEqual([1, 1]);
  });

  test.each([[[]], [["test-everything"]], [["build", "//packages/x:y"]], [["build", "--prebuilt"]], [["test", "//packages/x:y"]]])("refuses the arguments %p", (args) => {
    // Given
    const bazel = aFakeBazel();

    // When
    const { status, stderr } = run(bazel, ...args);

    // Then
    expect(status).toBe(2);
    expect(stderr).toContain("usage: scripts/bazel-e2e.sh build");
    expect(stderr).toContain("scripts/bazel-e2e.sh test [--prebuilt]");
    expect(bazel.calls()).toEqual([]);
  });
});

const LIVEKIT = "//packages/tddy-e2e/livekit:nonhermetic-test-livekit_terminal_rpc";
const ALL_KINDS = { [STARTERS]: `${STARTS_IT}\n${LIVEKIT}`, [OTHERS]: STARTS_NOTHING };
const optimized = (call: string[]) => call.includes("--compilation_mode=opt") || call.join(" ").includes("-c opt ");

describe("bazel-e2e.sh test", () => {
  /** A server that runs already, so no test starts a container. */
  const withServer = (bazel: FakeBazel) => ({ ...bazel, env: { ...bazel.env, LIVEKIT_TESTKIT_WS_URL: "ws://127.0.0.1:17880" } });
  const runTests = (bazel: FakeBazel, ...args: string[]) => run(withServer(bazel), "test", ...args);

  test("runs every test tagged `e2e` against the release-mode program, those that need LiveKit with a server", () => {
    // Given
    const bazel = aFakeBazel({ says: ALL_KINDS });

    // When
    const { status } = runTests(bazel);

    // Then
    const [hermetic, livekit, ...others] = bazel.callsOf("test");
    expect(status).toBe(0);
    expect(others).toEqual([]);
    expect([optimized(hermetic), optimized(livekit)]).toEqual([true, true]);
    expect(hermetic).toEqual(expect.arrayContaining([STARTS_IT, STARTS_NOTHING]));
    expect(hermetic).not.toContain(LIVEKIT);
    expect(livekit).toEqual(expect.arrayContaining(["--config=livekit", LIVEKIT]));
    expect(livekit).not.toContain(STARTS_IT);
  });

  test.each([
    ["one that needs no server", STARTS_IT],
    ["one that needs LiveKit", LIVEKIT],
  ])("a failed test fails the run, and the others run all the same: %s", (_, failing) => {
    // Given
    const bazel = aFakeBazel({ says: ALL_KINDS, failing: [failing] });

    // When
    const { status } = runTests(bazel);

    // Then
    expect(status).toBe(1);
    expect(bazel.callsOf("test")).toHaveLength(2);
    expect(bazel.callsOf("test")[0]).toContain("--keep_going");
  });

  test("builds nothing of its own accord", () => {
    const bazel = aFakeBazel({ says: ALL_KINDS });

    runTests(bazel);

    expect(bazel.callsOf("build")).toEqual([]);
  });

  describe("--prebuilt", () => {
    const hit = (mnemonic: string) => ({ mnemonic, cacheHit: true });
    const built = (...entries: { mnemonic: string; cacheHit?: boolean }[]) => ({ says: ALL_KINDS, ran: { build: entries } });

    test.each([
      ["everything came from the cache", [hit("Rustc"), hit("CargoBuildScriptRun")]],
      ["everything was there already", []],
    ])("%s: builds all of it first, runfiles included, and runs the tests", (_, entries) => {
      // Given
      const bazel = aFakeBazel(built(...entries));

      // When
      const { status } = runTests(bazel, "--prebuilt");

      // Then
      const [build, ...others] = bazel.callsOf("build");
      expect(status).toBe(0);
      expect(others).toEqual([]);
      expect(optimized(build)).toBe(true);
      expect(build).toEqual(expect.arrayContaining([STARTS_IT, STARTS_NOTHING, LIVEKIT]));
      expect(build).not.toContain(WITHOUT_RUNFILES);
      expect(bazel.callsOf("test")).toHaveLength(2);
    });

    test.each([
      ["something was built", [hit("Rustc"), { mnemonic: "Rustc" }, { mnemonic: "Rustc", cacheHit: false }], "2 Rustc"],
      ["a program of another kind ran", [{ mnemonic: "CppLink" }, { mnemonic: "Rustc" }], "1 CppLink,1 Rustc"],
    ])("%s: fails, says what, and runs no test", (_, entries, says) => {
      // Given
      const bazel = aFakeBazel(built(...entries));

      // When
      const { status, stderr } = runTests(bazel, "--prebuilt");

      // Then
      expect(status).toBe(1);
      expect(stderr).toContain(says);
      expect(bazel.callsOf("test")).toEqual([]);
    });

    test("Bazel did not say what it ran: fails and runs no test", () => {
      const bazel = aFakeBazel({ says: ALL_KINDS });

      const { status, stderr } = runTests(bazel, "--prebuilt");

      expect(status).toBe(1);
      expect(stderr).toContain("no execution log");
      expect(bazel.callsOf("test")).toEqual([]);
    });

    test("a failed build fails, and runs no test", () => {
      const bazel = aFakeBazel({ ...built(), exits: { build: 1 } });

      expect(runTests(bazel, "--prebuilt").status).toBe(1);
      expect(bazel.callsOf("test")).toEqual([]);
    });
  });
});
