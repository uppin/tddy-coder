import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";import { excludedUnder } from "./fixtures/acceptance-lists";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/**
 * Tests that need something Bazel's sandbox does not have (tmux, ssh, host root, cgroups) run when the
 * caller says the host has it: `scripts/bazel-acceptance.sh --capabilities host-root,cgroups <list>`.
 */

const ROOT = join(import.meta.dir, "..");
const RUNNER = join(import.meta.dir, "bazel-acceptance.sh");
const CAPABILITIES = join(import.meta.dir, "bazel-capabilities.sh");

const HERMETIC = "//packages/tddy-askpass:tddy-askpass-unit";
const NEEDS_ROOT = "//packages/tddy-supervisor:nonhermetic-tddy-supervisor-unit";
const NEEDS_CGROUPS = "//packages/tddy-sandbox-cgroups:nonhermetic-test-cgroups_confinement_acceptance";

function anAcceptanceList(...lines: string[]): string {
  const list = join(mkdtempSync(join(tmpdir(), "acceptance-")), "list.txt");
  writeFileSync(list, `${lines.join("\n")}\n`);
  return list;
}

const aListNeedingRootAndCgroups = () =>
  anAcceptanceList(
    `test ${HERMETIC}`,
    `nonhermetic-test host-root ${NEEDS_ROOT}`,
    `nonhermetic-test cgroups ${NEEDS_CGROUPS}`,
  );

/** Where Bazel leaves a target's log, under its `bazel-testlogs` directory. */
const logOf = (testlogs: string, label: string) => join(testlogs, ...label.slice(2).split(":"), "test.log");

/** What libtest leaves in a log when asked for the output of passing tests: `printed` is one test's. */
const aLogOfAPassingTest = (test: string, printed: string) =>
  [
    "running 1 test",
    `test ${test} ... ok`,
    "",
    "successes:",
    "",
    `---- ${test} stdout ----`,
    printed,
    "",
    "",
    "successes:",
    `    ${test}`,
    "",
    "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
    "",
  ].join("\n");

const SKIPPED = "SKIP: host forbids unprivileged user namespaces (cannot create the jail here)";

/**
 * A Bazel that, like Bazel, leaves a log for each target it tests under a `--config=`: `logs` says what a
 * target's holds, any other's is a passing test's, and a target in `unrun` gets none. `labels` names the
 * targets it writes logs for (the jail ones by default); `answers` go to the fake Bazel underneath.
 */
function aLoggingBazel({ logs = {}, unrun = [], failing = [], labels = [NEEDS_ROOT, NEEDS_CGROUPS], answers = {} }: { logs?: Record<string, string>; unrun?: string[]; failing?: string[]; labels?: string[]; answers?: import("./fixtures/fake-bazel").Answers } = {}): FakeBazel & { testlogs: string } {
  const testlogs = mkdtempSync(join(tmpdir(), "testlogs-"));
  const bazel = aFakeBazel({ failing, prints: { info: `${testlogs}\n`, ...answers.prints }, built: answers.built });
  const dir = mkdtempSync(join(tmpdir(), "logging-bazel-"));
  const writes = labels
    .filter((label) => !unrun.includes(label))
    .map((label, i) => {
      const log = join(dir, `log-${i}`);
      writeFileSync(log, logs[label] ?? aLogOfAPassingTest("a_test", ""));
      const written = logOf(testlogs, label);
      return `[[ " $* " == *" --config="*" ${label} "* ]] && mkdir -p '${dirname(written)}' && cp '${log}' '${written}'`;
    });
  const launcher = join(dir, "bazel");
  writeFileSync(launcher, ["#!/bin/bash", ...writes, `exec '${bazel.env.TDDY_BAZEL}' "$@"`, ""].join("\n"));
  chmodSync(launcher, 0o755);
  return { ...bazel, env: { TDDY_BAZEL: launcher }, testlogs };
}

/** The QEMU installation the fake Bazel "built", laid out where its `info` answer points. */
function layOutQemu(testlogs: string): string {
  const bin = join(testlogs, BUILT_QEMU, "bin");
  mkdirSync(bin, { recursive: true });
  writeFileSync(join(bin, "qemu-img"), "");
  chmodSync(join(bin, "qemu-img"), 0o755);
  return bin;
}

/** Where //bazel:qemu's built installation sits, relative to Bazel's execution root. */
const BUILT_QEMU = "bazel-out/k8-fastbuild/bin/bazel/qemu";
const NEEDS_QEMU = "//packages/tddy-vm:nonhermetic-test-library_unit";
/** The PATH `scripts/bazel-run.sh` gives Bazel, which the qemu tests get with Bazel's QEMU in front. */
const CLEAN_PATH = "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin";

function run(script: string, args: string[], env: Record<string, string | undefined>) {
  const result = spawnSync("/bin/bash", [script, ...args], { cwd: ROOT, env, encoding: "utf8" });
  return { status: result.status, stderr: result.stderr };
}

const accept = (bazel: FakeBazel, args: string[]) =>
  run(RUNNER, args, { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env });

/**
 * A copy of the acceptance runner in a repository whose capability check passes on any host: the real
 * one demands the qemu capability's host tools of the fixed CLEAN_PATH, which not every host has.
 */
function aRunnerWhoseCapabilitiesPass(): string {
  const root = mkdtempSync(join(tmpdir(), "acceptance-repo-"));
  mkdirSync(join(root, "scripts"), { recursive: true });
  copyFileSync(RUNNER, join(root, "scripts/bazel-acceptance.sh"));
  copyFileSync(join(ROOT, "snapshot-mode"), join(root, "snapshot-mode"));
  copyFileSync(join(ROOT, "scripts/bazel-run.sh"), join(root, "scripts/bazel-run.sh"));
  copyFileSync(join(ROOT, "scripts/bazel-qemu.sh"), join(root, "scripts/bazel-qemu.sh"));
  copyFileSync(join(ROOT, "scripts/bazel-skips.sh"), join(root, "scripts/bazel-skips.sh"));
  chmodSync(join(root, "scripts/bazel-skips.sh"), 0o755);
  writeFileSync(join(root, "scripts/bazel-capabilities.sh"), "#!/usr/bin/env bash\nexit 0\n");
  chmodSync(join(root, "scripts/bazel-capabilities.sh"), 0o755);
  return root;
}

const acceptInRepo = (root: string, bazel: FakeBazel, args: string[]) => {
  const result = spawnSync("/bin/bash", [join(root, "scripts/bazel-acceptance.sh"), ...args], {
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: result.status, stderr: result.stderr };
};

describe("bazel-acceptance.sh, the qemu capability", () => {
  test("runs the qemu-test targets after the hermetic ones, with Bazel's QEMU first on the tests' PATH", () => {
    // Given
    const root = aRunnerWhoseCapabilitiesPass();
    const bazel = aLoggingBazel({
      labels: [NEEDS_QEMU],
      answers: { prints: { cquery: `${BUILT_QEMU}\n` } },
    });
    const qemuBinDir = layOutQemu(bazel.testlogs);

    // When
    const result = acceptInRepo(root, bazel, [
      "--capabilities",
      "qemu",
      anAcceptanceList(`test ${HERMETIC}`, `qemu-test ${NEEDS_QEMU}`),
    ]);

    // Then
    expect(result.status).toBe(0);
    const configs = bazel.callsOf("test").map((call) => call.filter((arg) => arg.startsWith("--config=")));
    expect(configs).toEqual([[], ["--config=qemu"]]);
    expect(bazel.callsOf("test").flat()).toContain(`--test_env=PATH=${qemuBinDir}:${CLEAN_PATH}`);
  });

  test("a qemu test that skips itself fails the run", () => {
    // Given
    const root = aRunnerWhoseCapabilitiesPass();
    const bazel = aLoggingBazel({
      labels: [NEEDS_QEMU],
      logs: { [NEEDS_QEMU]: aLogOfAPassingTest("boots", SKIPPED) },
      answers: { prints: { cquery: `${BUILT_QEMU}\n` } },
    });
    layOutQemu(bazel.testlogs);

    // When
    const result = acceptInRepo(root, bazel, ["--capabilities", "qemu", anAcceptanceList(`qemu-test ${NEEDS_QEMU}`)]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${NEEDS_QEMU}: boots: ${SKIPPED}`);
  });

  test("without the capability a qemu-test line is built and not run", () => {
    // Given
    const bazel = aLoggingBazel();

    // When
    const result = accept(bazel, [
      "--capabilities",
      "host-root",
      anAcceptanceList(`test ${HERMETIC}`, `nonhermetic-test host-root ${NEEDS_ROOT}`, `qemu-test ${NEEDS_QEMU}`),
    ]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("build").flat()).toContain(NEEDS_QEMU);
    expect(bazel.callsOf("test").flat()).not.toContain(NEEDS_QEMU);
  });
});

describe("bazel-acceptance.sh --capabilities", () => {
  test("a named capability's tests run with that capability's Bazel config", () => {
    // Given
    const bazel = aLoggingBazel();

    // When
    const result = accept(bazel, ["--capabilities", "host-root", aListNeedingRootAndCgroups()]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("test")).toContainEqual(expect.arrayContaining(["--config=host-root", NEEDS_ROOT]));
  });

  test("a capability the caller does not name is built and not run", () => {
    // Given
    const bazel = aLoggingBazel();

    // When
    const result = accept(bazel, ["--capabilities", "host-root", aListNeedingRootAndCgroups()]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("build").flat()).toContain(NEEDS_CGROUPS);
    expect(bazel.callsOf("test").flat()).not.toContain(NEEDS_CGROUPS);
  });

  test("each capability runs in a Bazel call of its own, after the hermetic tests", () => {
    // Given
    const bazel = aLoggingBazel();

    // When
    accept(bazel, ["--capabilities", "host-root,cgroups", aListNeedingRootAndCgroups()]);

    // Then
    const configs = bazel.callsOf("test").map((call) => call.filter((arg) => arg.startsWith("--config=")));
    expect(configs).toEqual([[], ["--config=host-root"], ["--config=cgroups"]]);
  });

  test("a failing capability test fails the run", () => {
    // Given
    const bazel = aLoggingBazel({ failing: [NEEDS_ROOT] });
    const list = anAcceptanceList(`test ${HERMETIC}`, `nonhermetic-test host-root ${NEEDS_ROOT}`);

    // When
    const result = accept(bazel, ["--capabilities", "host-root", list]);

    // Then
    expect(bazel.callsOf("test").flat()).toContain(NEEDS_ROOT);
    expect(result.status).toBe(1);
  });

  test("a failing hermetic test does not keep a named capability's tests from running", () => {
    // Given
    const bazel = aLoggingBazel({ failing: [HERMETIC] });

    // When
    const result = accept(bazel, ["--capabilities", "host-root", aListNeedingRootAndCgroups()]);

    // Then
    expect(result.status).toBe(1);
    expect(bazel.callsOf("test").flat()).toContain(NEEDS_ROOT);
  });

  test("a capability nobody defined is refused before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = accept(bazel, ["--capabilities", "time-travel", aListNeedingRootAndCgroups()]);

    // Then
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain("time-travel");
    expect(bazel.calls()).toEqual([]);
  });
});

describe("bazel-acceptance.sh, an acceptance list", () => {
  test.each(["macos-build", "macos-test"])("refuses %s as an unknown directive, before Bazel runs", (directive) => {
    // Given
    const bazel = aLoggingBazel();
    const list = anAcceptanceList(`test ${HERMETIC}`, `${directive} ${HERMETIC}`);

    // When
    const result = accept(bazel, [list]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`unknown directive '${directive}'`);
    expect(bazel.calls()).toEqual([]);
  });
});

describe("a test of a named capability that skips itself", () => {
  const aCgroupsList = () => anAcceptanceList(`nonhermetic-test cgroups ${NEEDS_CGROUPS}`);
  const aBazelWhoseCgroupsTestPrints = (test: string, printed: string) =>
    aLoggingBazel({ logs: { [NEEDS_CGROUPS]: aLogOfAPassingTest(test, printed) } });

  test("fails the run, which names the test and its reason", () => {
    // Given
    const bazel = aBazelWhoseCgroupsTestPrints("runs_as_root_in_a_jail", SKIPPED);

    // When
    const result = accept(bazel, ["--capabilities", "cgroups", aCgroupsList()]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${NEEDS_CGROUPS}: runs_as_root_in_a_jail: ${SKIPPED}`);
  });

  test("is seen because libtest is asked for what passing tests printed", () => {
    // Given
    const bazel = aLoggingBazel();

    // When
    accept(bazel, ["--capabilities", "cgroups", aCgroupsList()]);

    // Then
    expect(bazel.callsOf("test")).toEqual([expect.arrayContaining(["--test_arg=--show-output"])]);
  });

  test("is seen when libtest wrote its line after the test's name", () => {
    // Given
    const bazel = aBazelWhoseCgroupsTestPrints("runs_as_root_in_a_jail", `test jail::runs_as_root_in_a_jail ... ${SKIPPED}`);

    // When
    const result = accept(bazel, ["--capabilities", "cgroups", aCgroupsList()]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${NEEDS_CGROUPS}: jail::runs_as_root_in_a_jail: test jail::runs_as_root_in_a_jail ... ${SKIPPED}`);
  });

  test("is told which capability its host was said to offer", () => {
    // Given
    const bazel = aLoggingBazel();

    // When
    accept(bazel, ["--capabilities", "cgroups", aCgroupsList()]);

    // Then
    expect(bazel.callsOf("test")).toEqual([expect.arrayContaining(["--test_env=TDDY_HOST_OFFERS=cgroups"])]);
  });

  test("is not one that only prints a word starting with skip", () => {
    // Given
    const bazel = aBazelWhoseCgroupsTestPrints("reads_the_prompt", "skipped 2 blank lines\nSKIP_QUESTIONS Build auth");

    // When
    const result = accept(bazel, ["--capabilities", "cgroups", aCgroupsList()]);

    // Then
    expect(result.status).toBe(0);
  });

  test("is not one an earlier run left in the log of a target this run did not test", () => {
    // Given a log from an hour ago, and a Bazel that fails to build the target now
    const testlogs = mkdtempSync(join(tmpdir(), "testlogs-"));
    const stale = logOf(testlogs, NEEDS_CGROUPS);
    mkdirSync(dirname(stale), { recursive: true });
    writeFileSync(stale, aLogOfAPassingTest("runs_as_root_in_a_jail", SKIPPED));
    const anHourAgo = new Date(Date.now() - 3_600_000);
    utimesSync(stale, anHourAgo, anHourAgo);
    const bazel = aFakeBazel({ failing: [NEEDS_CGROUPS], prints: { info: `${testlogs}\n` } });

    // When
    const result = accept(bazel, ["--capabilities", "cgroups", aCgroupsList()]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).not.toContain(SKIPPED);
  });

});

describe("a target of a named capability that passed without leaving a log", () => {
  test("fails the run, since nothing says its tests ran", () => {
    // Given
    const bazel = aLoggingBazel({ unrun: [NEEDS_CGROUPS] });
    const list = anAcceptanceList(`nonhermetic-test cgroups ${NEEDS_CGROUPS}`);

    // When
    const result = accept(bazel, ["--capabilities", "cgroups", list]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`${NEEDS_CGROUPS}: no test log from this run`);
  });
});

describe("bazel-capabilities.sh", () => {
  /** A directory with a `uname` that says the host is `system`. */
  const aHostRunning = (system: string) => {
    const dir = mkdtempSync(join(tmpdir(), `uname-${system}-`));
    writeFileSync(join(dir, "uname"), `#!/bin/sh\necho ${system}\n`);
    chmodSync(join(dir, "uname"), 0o755);
    return dir;
  };

  test("a host without tmux and ssh is told which tools are missing", () => {
    // When
    const result = run(CAPABILITIES, ["require", "host-tools"], { PATH: aHostRunning("Linux") });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tmux[^]*ssh/);
  });

  test("a Linux host needs no ripgrep of its own: its tests get Bazel's", () => {
    // When
    const result = run(CAPABILITIES, ["require", "host-tools"], { PATH: aHostRunning("Linux") });

    // Then
    expect(result.stderr).not.toMatch(/\brg\b/);
  });

  test("a macOS host needs ripgrep, which a jail test there runs from PATH", () => {
    // When
    const result = run(CAPABILITIES, ["require", "host-tools"], { PATH: aHostRunning("Darwin") });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/\brg\b/);
  });

  test("a capability that needs no host tool is available on any host", () => {
    // Given
    const anEmptyPath = mkdtempSync(join(tmpdir(), "no-tools-"));

    // When
    const result = run(CAPABILITIES, ["require", "host-root", "cgroups"], { PATH: anEmptyPath });

    // Then
    expect(result.status).toBe(0);
  });

  describe("qemu", () => {
    /** A PATH with the seed-ISO and SSH tools, and nothing else. */
    const aPathWithTheHostTools = () => {
      const dir = mkdtempSync(join(tmpdir(), "qemu-tools-"));
      for (const tool of ["xorriso", "ssh-keygen", "ssh"]) {
        writeFileSync(join(dir, tool), "#!/bin/sh\n");
        chmodSync(join(dir, tool), 0o755);
      }
      return dir;
    };

    test("on Linux it needs the seed-ISO and SSH tools, and no qemu-img: Bazel builds the QEMU", () => {
      // Given
      const path = aPathWithTheHostTools();

      // When
      const result = run(CAPABILITIES, ["require", "qemu"], { PATH: path });

      // Then
      expect(result.status).toBe(0);
    });

    test("on macOS it also needs the host's qemu-img, which Bazel cannot build there", () => {
      // Given
      const path = aPathWithTheHostTools();
      const uname = join(mkdtempSync(join(tmpdir(), "uname-darwin-")), "uname");
      writeFileSync(uname, "#!/bin/sh\necho Darwin\n");
      chmodSync(uname, 0o755);

      // When
      const result = run(CAPABILITIES, ["require", "qemu"], { PATH: `${dirname(uname)}:${path}` });

      // Then
      expect(result.status).toBe(1);
      expect(result.stderr).toContain("qemu-img");
    });

    test("a missing seed-ISO tool is named", () => {
      // Given
      const path = mkdtempSync(join(tmpdir(), "no-xorriso-"));
      writeFileSync(join(path, "ssh"), "#!/bin/sh\n");
      chmodSync(join(path, "ssh"), 0o755);

      // When
      const result = run(CAPABILITIES, ["require", "qemu"], { PATH: path });

      // Then
      expect(result.status).toBe(1);
      expect(result.stderr).toContain("xorriso");
    });
  });
});

describe("the Bazel check", () => {
  const workflow = readFileSync(join(ROOT, ".github", "workflows", "bazel.yml"), "utf8");

  test("lifts the user-namespace restriction that made the jail suites skip themselves", () => {
    expect(workflow).toContain("kernel.apparmor_restrict_unprivileged_userns=0");
  });
});

describe("the acceptance lists", () => {
  test("no test is left out for want of tmux, ssh, ripgrep, a seatbelt or the supervisor binary", () => {
    // When
    const excluded = excludedUnder(
      "packages/tddy-agent-launch",
      "packages/tddy-cli-sessions",
      "packages/tddy-daemon-rpc",
      "packages/tddy-daemon-sandbox",
      "packages/tddy-sandbox-app",
      "packages/tddy-supervisor",
      "packages/tddy-session-lifecycle/tests/ssh_exec_start_acceptance.rs",
      "packages/tddy-tool-engine/tests/grep_context_acceptance.rs",
      "packages/tddy-tool-engine/tests/remote_shell_exec_acceptance.rs",
      "packages/tddy-tool-engine/tests/search_window_engine.rs",
      "packages/tddy-tool-engine/whole/wiring-tests/tests/remote_shell_over_ssh_acceptance.rs",
      "packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs",
      "packages/tddy-worktree-service/whole/wiring-tests/tests/target_worktree_actions_acceptance.rs",
      "packages/tddy-worktree-service/whole/wiring-tests/tests/target_worktree_stats_acceptance.rs",
    );

    // Then
    expect(excluded).toEqual([]);
  });
});
