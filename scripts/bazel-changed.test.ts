import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { appendFileSync, chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type BuildEvent, discardTested, testsPass, verdictOf } from "./bazel-changed";
import { targetsOfShard } from "./bazel-changed-shards";
import { aFakeBazel } from "./fixtures/fake-bazel";

/** `scripts/bazel-changed.ts` compiles what the changed Rust code needs, tests it, and lints it: one command each. */

const TEST = "//packages/core:test-shape";
const OTHER_TEST = "//packages/core:core-unit";
const LIBRARY = "//packages/core:core";

const tested = (label: string, overallStatus: string): BuildEvent => ({ id: { testSummary: { label } }, testSummary: { overallStatus } });
/** Bazel leaves `success` out of the event of a failed action. */
const failedAction = (label: string, type: string): BuildEvent => ({ id: { actionCompleted: { label } }, action: { type } });
const skipped = (label: string): BuildEvent => ({ id: { targetCompleted: { label } }, aborted: { reason: "SKIPPED" } });
const finished = (code: number): BuildEvent => ({ id: {}, finished: { exitCode: code === 0 ? { name: "SUCCESS" } : { name: "X", code } } });

const passes = (events: BuildEvent[], expected: string[]) => testsPass(verdictOf(events, expected));

describe("the verdict on a test run", () => {
  test("it passes when every test passed", () => {
    expect(passes([tested(TEST, "PASSED"), finished(0)], [TEST])).toBe(true);
  });

  test.each(["FAILED", "TIMEOUT"])("a test that ended %s fails it, and is named", (status) => {
    // When
    const verdict = verdictOf([tested(TEST, status), tested(OTHER_TEST, "PASSED"), finished(3)], [TEST, OTHER_TEST]);

    // Then
    expect(verdict).toMatchObject({ ran: 2, failedTests: [TEST], other: [] });
    expect(testsPass(verdict)).toBe(false);
  });

  test("code that does not compile fails it, and is named", () => {
    // When
    const verdict = verdictOf([failedAction(LIBRARY, "Rustc"), tested(TEST, "NO_STATUS"), finished(1)], [TEST]);

    // Then
    expect(verdict).toMatchObject({ ran: 0, missingTests: [TEST], other: [`${LIBRARY}: Rustc failed`] });
    expect(testsPass(verdict)).toBe(false);
  });

  test("a test without a result fails it", () => {
    expect(passes([tested(TEST, "PASSED"), finished(0)], [TEST, OTHER_TEST])).toBe(false);
  });

  test("a test for another platform is left out, not missing", () => {
    // When
    const verdict = verdictOf([skipped(TEST), finished(4)], [TEST]);

    // Then
    expect(verdict.skippedTests).toEqual([TEST]);
    expect(testsPass(verdict)).toBe(true);
  });

  test.each([
    ["never finished", [tested(TEST, "PASSED")]],
    ["failed without saying what", [tested(TEST, "PASSED"), finished(1)]],
    ["crashed", [tested(TEST, "PASSED"), finished(37)]],
  ])("a run that %s fails it", (_, events) => {
    expect(passes(events, [TEST])).toBe(false);
  });
});

describe("discarding the programs of finished tests", () => {
  const aRun = () => {
    const dir = mkdtempSync(join(tmpdir(), "tested-"));
    const events = join(dir, "events.json");
    const program = (label: string) => join(dir, "bin", label.slice(2).replace(":", "/"));
    mkdirSync(join(dir, "bin/packages/core"), { recursive: true });
    for (const label of [TEST, OTHER_TEST, LIBRARY]) writeFileSync(program(label), "12345");
    const discard = discardTested(events, join(dir, "bin"), [TEST, OTHER_TEST]);
    const report = (text: string) => {
      appendFileSync(events, text);
      discard.poll();
    };
    /** Bazel runs the command again: it empties the file and writes it from the start. */
    const restart = (text: string) => {
      writeFileSync(events, text);
      discard.poll();
    };
    const replace = (text: string) => {
      writeFileSync(`${events}.new`, text);
      renameSync(`${events}.new`, events);
      discard.poll();
    };
    const link = (label: string) => writeFileSync(program(label), "12345");
    return { discard, report, restart, replace, link, left: () => [TEST, OTHER_TEST, LIBRARY].filter((label) => existsSync(program(label))) };
  };
  const line = (event: BuildEvent) => `${JSON.stringify(event)}\n`;
  /** The first event of every run of a command, retries included, holds an id of its own. */
  const started = (uuid: string) => `${JSON.stringify({ id: { started: {} }, started: { uuid } })}\n`;

  test("a program goes once its test is done, passed or failed, and the others stay", () => {
    // Given
    const bazel = aRun();
    bazel.discard.poll(); // before Bazel wrote anything

    // When
    bazel.report(line(tested(TEST, "FAILED")));

    // Then
    expect(bazel.left()).toEqual([OTHER_TEST, LIBRARY]);
    expect(bazel.discard.total).toEqual({ programs: 1, bytes: 5 });
  });

  test("an event that Bazel has half written counts once it is whole", () => {
    // Given
    const bazel = aRun();
    const event = line(tested(TEST, "PASSED"));

    // When
    bazel.report(event.slice(0, 20));
    const before = bazel.left();
    bazel.report(event.slice(20));

    // Then
    expect(before).toContain(TEST);
    expect(bazel.left()).not.toContain(TEST);
  });

  test("only a test's own program goes", () => {
    // Given
    const bazel = aRun();

    // When
    bazel.report(line(tested(LIBRARY, "PASSED")) + line(skipped(TEST)));

    // Then
    expect(bazel.left()).toEqual([TEST, OTHER_TEST, LIBRARY]);
  });

  for (const how of ["restart", "replace"] as const) {
    test(`a retry that starts the file over is read from its start (${how})`, () => {
      // Given a first run that stopped within an event
      const bazel = aRun();
      bazel.report(started("first") + line(tested(TEST, "PASSED")) + line(tested(OTHER_TEST, "PASSED")).slice(0, 20));

      // When
      bazel[how](started("retry"));
      bazel.report(line(tested(OTHER_TEST, "PASSED")));

      // Then
      expect(bazel.left()).toEqual([LIBRARY]);
    });
  }

  test("a retry whose file is already longer than what was read is read from its start", () => {
    // Given
    const bazel = aRun();
    bazel.report(started("first") + line(tested(TEST, "PASSED")));

    // When
    bazel.restart(started("retry") + line(tested(OTHER_TEST, "PASSED")) + line(skipped(LIBRARY)).repeat(10));

    // Then
    expect(bazel.left()).toEqual([LIBRARY]);
  });

  test("a program that a retry links again goes again", () => {
    // Given
    const bazel = aRun();
    bazel.report(started("first") + line(tested(TEST, "PASSED")));

    // When
    bazel.link(TEST);
    bazel.restart(started("retry"));
    const whileItRuns = bazel.left();
    bazel.report(line(tested(TEST, "PASSED")));

    // Then
    expect(whileItRuns).toContain(TEST);
    expect(bazel.left()).toEqual([OTHER_TEST, LIBRARY]);
  });
});

describe("bazel-changed.ts", () => {
  const aSelection = (lists: { build: string[]; check: string[]; tests: string[]; link?: string[] }) => {
    const dir = mkdtempSync(join(tmpdir(), "changed-"));
    for (const [name, labels] of Object.entries({ link: [], ...lists })) writeFileSync(join(dir, `${name}.txt`), labels.map((label) => `${label}\n`).join(""));
    return dir;
  };
  const run = (command: string, selection: string, env: Record<string, string>, ...more: string[]) => {
    const { status, stdout, stderr } = spawnSync(process.execPath, [join(import.meta.dir, "bazel-changed.ts"), command, "--selection", selection, ...more], {
      env: { PATH: process.env.PATH, HOME: process.env.HOME, ...env },
      encoding: "utf8",
    });
    return { status, stdout, stderr };
  };
  const selection = aSelection({ build: [LIBRARY, TEST], check: [LIBRARY, TEST], tests: [TEST] });

  test("builds what the lint and the tests of the selection need, and no program, before anything is tested", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = run("build", selection, bazel.env);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls().map((call) => call[0])).toEqual(["build"]);
    expect(bazel.calls()[0]).toEqual(
      expect.arrayContaining([
        "--aspects=//bazel:lint_prerequisites.bzl%lint_prerequisites",
        "--output_groups=lint_prerequisites",
        `--target_pattern_file=${join(selection, "build.txt")}`,
      ]),
    );
  });

  test("a build that fails fails", () => {
    expect(run("build", selection, aFakeBazel({ exits: { build: 1 } }).env).status).toBe(1);
  });

  /** The targets a call of Bazel was given. */
  const targetsOf = (call: string[]) =>
    readFileSync((call.find((arg) => arg.startsWith("--target_pattern_file=")) ?? "").replace(/^[^=]*=/, ""), "utf8").split("\n").filter(Boolean);

  test("runs the tests of the selection, without the lint and the tests that need the host", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    run("test", selection, bazel.env);

    // Then
    const [call, ...others] = bazel.callsOf("test");
    expect(others).toEqual([]);
    expect(call).toEqual(expect.arrayContaining(["--keep_going", "--test_tag_filters=-external,-web"]));
    expect(targetsOf(call)).toEqual([TEST]);
    expect(call).not.toContain("--config=lint");
  });

  test("a program and a host test that depend on the change are linked in their shard with the tests, and not missed among the results", () => {
    // Given
    const [program, hostTest] = ["//packages/cli:bin-cli", "//packages/cli:nonhermetic-test-room"];
    const linked = aSelection({ build: [], check: [], tests: [TEST], link: [program, hostTest] });
    const bazel = aFakeBazel();

    // When
    const all = run("test", linked, bazel.env);
    for (const shard of ["1of2", "2of2"]) run("test", linked, bazel.env, "--shard", shard);

    // Then
    const [whole, ...shards] = bazel.callsOf("test").map(targetsOf);
    expect(whole).toEqual([TEST, program, hostTest]);
    expect(shards.flat().sort()).toEqual([TEST, program, hostTest].sort());
    expect(all.stderr).toContain(`tests without a result:\n  ${TEST}\n`);
    expect(all.stderr).not.toContain(program);
  });

  test("runs only the tests of its shard", () => {
    // Given
    const all = Array.from({ length: 40 }, (_, i) => `//packages/core:test-${i}`);
    const bazel = aFakeBazel();

    // When
    run("test", aSelection({ build: [], check: [], tests: all }), bazel.env, "--shard", "3of6");

    // Then
    const [call] = bazel.callsOf("test");
    expect(targetsOf(call)).toEqual(targetsOfShard(all, "3of6"));
    expect(targetsOf(call).length).toBeLessThan(all.length);
  });

  test("a shard is for the lint and the tests: everything they need is compiled in one job", () => {
    expect(run("build", selection, aFakeBazel().env, "--shard", "3of6").status).toBe(2);
  });

  test("lints only the targets of its shard, and proves first that the lint can fail", () => {
    // Given
    const all = Array.from({ length: 40 }, (_, i) => `//packages/core:lib-${i}`);
    const bazel = aFakeBazel();

    // When
    const { stderr } = run("lint", aSelection({ build: [], check: all, tests: [] }), bazel.env, "--shard", "3of6");

    // Then
    expect(targetsOf(bazel.callsOf("build").at(-1) ?? [])).toEqual(targetsOfShard(all, "3of6"));
    expect(stderr).toContain("canaries");
  });

  test("a Bazel that leaves no events fails the tests", () => {
    expect(run("test", selection, aFakeBazel().env).status).toBe(1);
  });

  test("names the tests that failed in a file, and not those without a result", () => {
    // Given: a Bazel that reports one failed test, and stops before the other is done
    const [bin, failed] = [mkdtempSync(join(tmpdir(), "bazel-")), join(mkdtempSync(join(tmpdir(), "failed-")), "tests.txt")];
    const event = JSON.stringify({ id: { testSummary: { label: TEST } }, testSummary: { overallStatus: "FAILED" } });
    writeFileSync(join(bin, "bazel"), `#!/bin/sh\nfor arg; do case "$arg" in --build_event_json_file=*) echo '${event}' > "\${arg#*=}";; esac; done\nexit 3\n`, { mode: 0o755 });

    // When
    run("test", aSelection({ build: [], check: [], tests: [TEST, OTHER_TEST] }), { TDDY_BAZEL: join(bin, "bazel") }, "--failed-tests", failed);

    // Then
    expect(readFileSync(failed, "utf8")).toBe(`${TEST}\n`);
  });

  test.each([["build", "--discard-tested"], ["lint", "--failed-tests=x"], ["test", "--retry"]])("%s refuses %s", (command, option) => {
    expect(run(command, selection, aFakeBazel().env, option).status).toBe(2);
  });

  test("a selection with no test to run passes without starting Bazel", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = run("test", aSelection({ build: [LIBRARY], check: [LIBRARY], tests: [] }), bazel.env);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls()).toEqual([]);
  });

  test("a lint that does not reject its canaries fails, whatever it says of the code", () => {
    // When
    const result = run("lint", selection, aFakeBazel().env);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("the lint did not reject its canaries");
  });

  test("lints everything that is checked, tests included, and runs none", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    run("lint", selection, bazel.env);

    // Then
    expect(bazel.callsOf("test")).toEqual([]);
    expect(bazel.callsOf("build").at(-1)).toEqual(expect.arrayContaining(["--config=lint", "--config=format", "--keep_going"]));
    expect(targetsOf(bazel.callsOf("build").at(-1) ?? [])).toEqual([LIBRARY, TEST]);
  });

  test("a change that only runs tests has nothing to lint, and Bazel is not asked to lint an empty list", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    run("lint", aSelection({ build: [TEST], check: [], tests: [TEST] }), bazel.env);

    // Then
    expect(bazel.callsOf("build").flat().filter((arg) => arg.startsWith("--target_pattern_file="))).toEqual([]);
  });

  test("a missing selection is an error, not an empty one", () => {
    expect(run("build", "/nonexistent", aFakeBazel().env).status).not.toBe(0);
  });
});

const ROOT = join(import.meta.dir, "..");

/**
 * A copy of the script in a repository of its own, whose capability check answers as told on any host and records
 * what it was asked: the real one looks for tmux and ssh on a fixed PATH, which not every host has.
 */
const aRepository = ({ offersTheTools = true } = {}) => {
  const root = mkdtempSync(join(tmpdir(), "host-repo-"));
  mkdirSync(join(root, "scripts"));
  for (const file of ["scripts/bazel-changed.ts", "scripts/bazel-changed-shards.ts", "scripts/bazel-affected.ts", "scripts/real-git.ts", "scripts/workspace-lines.ts", "scripts/bazel-run.sh", "scripts/bazel-skips.sh", "scripts/bazel-livekit.sh", "scripts/livekit-ci-server.sh", "snapshot-mode", ".bazelversion"]) {
    copyFileSync(join(ROOT, file), join(root, file));
    chmodSync(join(root, file), 0o755);
  }
  writeFileSync(join(root, "scripts/bazel-capabilities.sh"), `#!/usr/bin/env bash\necho "$* on $PATH" >> '${root}/asked'\nexit ${offersTheTools ? 0 : 1}\n`, { mode: 0o755 });
  return root;
};

type Ran = { status?: "PASSED" | "FAILED"; printed?: string };
/** A Bazel that, like Bazel, reports each test it was given and leaves its log. */
const aBazelThatRuns = (ran: Record<string, Ran>) => {
  const testlogs = mkdtempSync(join(tmpdir(), "testlogs-"));
  const inner = aFakeBazel({ prints: { info: `${testlogs}\n` } });
  const dir = mkdtempSync(join(tmpdir(), "host-bazel-"));
  const events = join(dir, "events");
  const status = Object.values(ran).some((test) => test.status === "FAILED") ? 3 : 0;
  const writes = Object.entries(ran).map(([label, { status = "PASSED", printed = "" }], i) => {
    const log = join(dir, `log-${i}`);
    writeFileSync(log, `---- a_test stdout ----\n${printed}\n`);
    const target = join(testlogs, ...label.slice(2).split(":"));
    appendFileSync(events, `${JSON.stringify(tested(label, status))}\n`);
    return `mkdir -p '${target}' && cp '${log}' '${target}/test.log'`;
  });
  appendFileSync(events, `${JSON.stringify(finished(status))}\n`);
  const launcher = join(dir, "bazel");
  writeFileSync(
    launcher,
    [
      "#!/bin/bash",
      `'${inner.env.TDDY_BAZEL}' "$@"`,
      `for arg; do case "$arg" in --build_event_json_file=*) events="\${arg#*=}" ;; esac; done`,
      `if [ -n "$events" ]; then cp '${events}' "$events"`,
      ...writes,
      `exit ${status}; fi`,
      "",
    ].join("\n"),
    { mode: 0o755 },
  );
  return { ...inner, env: { TDDY_BAZEL: launcher } };
};

describe("bazel-changed.ts test --host-tools", () => {
  const TMUX = "//packages/app:nonhermetic-test-tabs";
  const JAIL = "//packages/app:nonhermetic-test-jail";
  const CLEAN_PATH = "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin";
  const aHostSelection = (...labels: string[]) => {
    const dir = mkdtempSync(join(tmpdir(), "host-selection-"));
    writeFileSync(join(dir, "host-tests.txt"), labels.map((label) => `${label}\n`).join(""));
    return dir;
  };

  const testHostTools = (root: string, selection: string, env: Record<string, string>) => {
    const { status, stderr } = spawnSync(process.execPath, [join(root, "scripts/bazel-changed.ts"), "test", "--host-tools", "--selection", selection], {
      env: { PATH: process.env.PATH, HOME: process.env.HOME, ...env },
      encoding: "utf8",
    });
    return { status, stderr };
  };

  test("runs the listed tests with the three capabilities' configs, after asking whether the host offers them", () => {
    // Given
    const root = aRepository();
    const bazel = aBazelThatRuns({ [TMUX]: {}, [JAIL]: {} });

    // When
    const result = testHostTools(root, aHostSelection(TMUX, JAIL), bazel.env);

    // Then
    expect(result.status).toBe(0);
    expect(readFileSync(join(root, "asked"), "utf8")).toBe(`require host-tools host-root cgroups on ${CLEAN_PATH}\n`);
    const [call, ...others] = bazel.callsOf("test");
    expect(others).toEqual([]);
    expect(call.slice(1).filter((arg) => !/^--(build_event_json_file|target_pattern_file)=/.test(arg))).toEqual([
      "--keep_going",
      "--skip_incompatible_explicit_targets",
      "--config=host-tools",
      "--config=host-root",
      "--config=cgroups",
      "--test_tag_filters=host-tools,host-root,cgroups",
      "--test_arg=--show-output",
      "--test_env=TDDY_HOST_OFFERS=host-tools,host-root,cgroups",
      "--test_output=all",
    ]);
  });

  test("a test that skips itself fails the run, which names it and why", () => {
    // Given
    const bazel = aBazelThatRuns({ [TMUX]: {}, [JAIL]: { printed: "SKIP: host forbids unprivileged user namespaces" } });

    // When
    const result = testHostTools(aRepository(), aHostSelection(TMUX, JAIL), bazel.env);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${JAIL}: a_test: SKIP: host forbids unprivileged user namespaces`);
  });

  test("a failed test fails the run", () => {
    expect(testHostTools(aRepository(), aHostSelection(TMUX), aBazelThatRuns({ [TMUX]: { status: "FAILED" } }).env).status).toBe(1);
  });

  test("a host without the tools fails before Bazel starts", () => {
    // Given
    const bazel = aBazelThatRuns({ [TMUX]: {} });

    // When
    const result = testHostTools(aRepository({ offersTheTools: false }), aHostSelection(TMUX), bazel.env);

    // Then
    expect(result.status).toBe(1);
    expect(bazel.calls()).toEqual([]);
  });

  test("an empty list passes without starting Bazel", () => {
    // Given
    const bazel = aBazelThatRuns({});

    // When
    const result = testHostTools(aRepository(), aHostSelection(), bazel.env);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls()).toEqual([]);
  });

  test("takes no shard, and is only for test", () => {
    const refused = (...args: string[]) =>
      spawnSync(process.execPath, [join(import.meta.dir, "bazel-changed.ts"), ...args, "--selection", aHostSelection()]).status;

    expect([refused("test", "--host-tools", "--shard", "1of6"), refused("lint", "--host-tools"), refused("build", "--host-tools")]).toEqual([2, 2, 2]);
  });
});

describe("bazel-changed.ts test --livekit", () => {
  const ROOM = "//packages/app:nonhermetic-test-room";
  const CALL = "//packages/app:nonhermetic-test-call";
  const SERVER = "ws://127.0.0.1:17880";

  const aLiveKitSelection = (...labels: string[]) => {
    const dir = mkdtempSync(join(tmpdir(), "livekit-selection-"));
    writeFileSync(join(dir, "livekit-tests.txt"), labels.map((label) => `${label}\n`).join(""));
    return dir;
  };

  /** With a server already running, which scripts/bazel-livekit.sh then uses: it starts none. */
  const testLiveKit = (root: string, selection: string, env: Record<string, string>) => {
    const { status, stderr } = spawnSync(process.execPath, [join(root, "scripts/bazel-changed.ts"), "test", "--livekit", "--selection", selection], {
      env: { PATH: process.env.PATH, HOME: process.env.HOME, LIVEKIT_TESTKIT_WS_URL: SERVER, ...env },
      encoding: "utf8",
    });
    return { status, stderr };
  };

  test("runs exactly the listed tests through scripts/bazel-livekit.sh, against one server", () => {
    // Given
    const bazel = aBazelThatRuns({ [ROOM]: {}, [CALL]: {} });

    // When
    const result = testLiveKit(aRepository(), aLiveKitSelection(ROOM, CALL), bazel.env);

    // Then
    expect(result.status).toBe(0);
    const [call, ...others] = bazel.callsOf("test");
    expect(others).toEqual([]);
    expect(call.slice(call.indexOf("--") + 1)).toEqual([ROOM, CALL]);
    expect(call).toEqual(expect.arrayContaining(["--config=livekit", "--keep_going", "--skip_incompatible_explicit_targets", `--test_env=LIVEKIT_TESTKIT_WS_URL=${SERVER}`]));
  });

  test("a failed test fails the run", () => {
    expect(testLiveKit(aRepository(), aLiveKitSelection(ROOM), aBazelThatRuns({ [ROOM]: { status: "FAILED" } }).env).status).toBe(1);
  });

  test("a listed test without a result fails the run", () => {
    // Given a Bazel that reports only one of the two
    const bazel = aBazelThatRuns({ [ROOM]: {} });

    // When
    const result = testLiveKit(aRepository(), aLiveKitSelection(ROOM, CALL), bazel.env);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`tests without a result:\n  ${CALL}\n`);
  });

  test("an empty list passes without starting Bazel, which would run every LiveKit test", () => {
    // Given
    const bazel = aBazelThatRuns({});

    // When
    const result = testLiveKit(aRepository(), aLiveKitSelection(), bazel.env);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls()).toEqual([]);
  });

  test("takes no shard, is only for test, and not together with the host's tools", () => {
    const refused = (...args: string[]) =>
      spawnSync(process.execPath, [join(import.meta.dir, "bazel-changed.ts"), ...args, "--selection", aLiveKitSelection()]).status;

    expect([
      refused("test", "--livekit", "--shard", "1of6"),
      refused("test", "--livekit", "--host-tools"),
      refused("lint", "--livekit"),
      refused("build", "--livekit"),
    ]).toEqual([2, 2, 2, 2]);
  });
});
