import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** The web tests that start a Rust program, run by `scripts/bazel-web-rust.sh`. */

const ROOT = join(import.meta.dir, "..");
const COMPONENT = "//packages/tddy-livekit-rpc-web:component-1";
const UNIT = "//packages/tddy-rust-typescript-tests:unit";

/** What the script asks Bazel for: the tests tagged `web-rust`, by whether they need LiveKit. */
const TAGGED = 'let web = attr(tags, "\\bweb-rust\\b", tests(//packages/...)) in $web';
const LIVEKIT = `${TAGGED} intersect attr(tags, "\\blivekit\\b", $web)`;
const OTHERS = `${TAGGED} except attr(tags, "\\blivekit\\b", $web)`;
const BOTH_KINDS = { [LIVEKIT]: COMPONENT, [OTHERS]: UNIT };

/** A server that runs already, so no test starts a container. */
function run(bazel: FakeBazel, ...args: string[]) {
  const { status, stderr } = spawnSync("bash", [join(import.meta.dir, "bazel-web-rust.sh"), ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, LIVEKIT_TESTKIT_WS_URL: "ws://127.0.0.1:17880", ...bazel.env },
    encoding: "utf8",
  });
  return { status, stderr };
}

const optimizedWithoutRust = (call: string[]) => call.includes("--compilation_mode=opt") && call.includes("--run_under=/usr/bin/env");

describe("bazel-web-rust.sh", () => {
  test("runs every test tagged `web-rust` against the release-mode programs, those that need LiveKit with a server", () => {
    // Given
    const bazel = aFakeBazel({ says: BOTH_KINDS });

    // When
    const { status } = run(bazel);

    // Then
    const [plain, livekit, ...others] = bazel.callsOf("test");
    expect(status).toBe(0);
    expect(others).toEqual([]);
    expect([optimizedWithoutRust(plain), optimizedWithoutRust(livekit)]).toEqual([true, true]);
    expect(plain).toContain(UNIT);
    expect(plain).not.toContain(COMPONENT);
    expect(livekit).toEqual(expect.arrayContaining(["--config=livekit", COMPONENT]));
    expect(livekit).not.toContain(UNIT);
    expect(bazel.callsOf("build")).toEqual([]);
  });

  test.each([
    ["the one that needs no server", UNIT],
    ["the one that needs LiveKit", COMPONENT],
  ])("a failed test fails the run, and the others run all the same: %s", (_, failing) => {
    const bazel = aFakeBazel({ says: BOTH_KINDS, failing: [failing] });

    expect(run(bazel).status).toBe(1);
    expect(bazel.callsOf("test")).toHaveLength(2);
  });

  test.each([
    ["no tagged test needs LiveKit", { says: { [OTHERS]: UNIT } }],
    ["every tagged test needs LiveKit", { says: { [LIVEKIT]: COMPONENT } }],
    ["the query fails", { says: BOTH_KINDS, exits: { query: 7 } }],
  ])("%s: fails and runs nothing", (_, answers) => {
    const bazel = aFakeBazel(answers);

    expect(run(bazel).status).toBe(1);
    expect(bazel.callsOf("test")).toEqual([]);
  });

  test.each([[["everything"]], [["--prebuilt", "--prebuilt"]]])("refuses the arguments %p", (args) => {
    const bazel = aFakeBazel();

    const { status, stderr } = run(bazel, ...args);

    expect(status).toBe(2);
    expect(stderr).toContain("usage: scripts/bazel-web-rust.sh [--prebuilt]");
    expect(bazel.calls()).toEqual([]);
  });

  describe("--prebuilt", () => {
    const built = (...entries: { mnemonic: string; cacheHit?: boolean }[]) => ({ says: BOTH_KINDS, ran: { build: entries } });

    test("web actions may run, and Rust may come from the cache: builds all of it first, then runs the tests", () => {
      // Given
      const bazel = aFakeBazel(built({ mnemonic: "Rustc", cacheHit: true }, { mnemonic: "TsProjectEmit" }, { mnemonic: "ViteBundle" }, { mnemonic: "CopyFile" }));

      // When
      const { status, stderr } = run(bazel, "--prebuilt");

      // Then
      const [build] = bazel.callsOf("build");
      expect([status, stderr]).toEqual([0, ""]);
      expect(build).toEqual(expect.arrayContaining([COMPONENT, UNIT]));
      expect(optimizedWithoutRust(build)).toBe(true);
      expect(bazel.callsOf("test")).toHaveLength(2);
    });

    test("Bazel does not sort the log it is judged by: sorting holds all of it in memory at once", () => {
      // Given
      const bazel = aFakeBazel(built());

      // When
      run(bazel, "--prebuilt");

      // Then
      expect(bazel.callsOf("build")).toHaveLength(1);
      expect(bazel.callsOf("build")[0]).toContain("--noexecution_log_sort");
    });

    test.each([["Rustc"], ["CargoBuildScriptRun"], ["CppCompile"], ["SomethingNew"]])("Bazel ran a %s action itself: fails, names it, and runs no test", (mnemonic) => {
      // Given
      const bazel = aFakeBazel(built({ mnemonic: "ViteBundle" }, { mnemonic }));

      // When
      const { status, stderr } = run(bazel, "--prebuilt");

      // Then
      expect(status).toBe(1);
      expect(stderr).toContain(`1 ${mnemonic}`);
      expect(stderr).not.toContain("ViteBundle");
      expect(bazel.callsOf("test")).toEqual([]);
    });
  });
});
