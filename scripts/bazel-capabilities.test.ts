import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { excludedUnder } from "./fixtures/acceptance-lists";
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

function run(script: string, args: string[], env: Record<string, string | undefined>) {
  const result = spawnSync("/bin/bash", [script, ...args], { cwd: ROOT, env, encoding: "utf8" });
  return { status: result.status, stderr: result.stderr };
}

const accept = (bazel: FakeBazel, args: string[]) =>
  run(RUNNER, args, { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env });

describe("bazel-acceptance.sh --capabilities", () => {
  test("a named capability's tests run with that capability's Bazel config", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = accept(bazel, ["--capabilities", "host-root", aListNeedingRootAndCgroups()]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("test")).toContainEqual(expect.arrayContaining(["--config=host-root", NEEDS_ROOT]));
  });

  test("a capability the caller does not name is built and not run", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = accept(bazel, ["--capabilities", "host-root", aListNeedingRootAndCgroups()]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("build").flat()).toContain(NEEDS_CGROUPS);
    expect(bazel.callsOf("test").flat()).not.toContain(NEEDS_CGROUPS);
  });

  test("each capability runs in a Bazel call of its own, after the hermetic tests", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    accept(bazel, ["--capabilities", "host-root,cgroups", aListNeedingRootAndCgroups()]);

    // Then
    const configs = bazel.callsOf("test").map((call) => call.filter((arg) => arg.startsWith("--config=")));
    expect(configs).toEqual([[], ["--config=host-root"], ["--config=cgroups"]]);
  });

  test("a failing capability test fails the run", () => {
    // Given
    const bazel = aFakeBazel({ failing: [NEEDS_ROOT] });
    const list = anAcceptanceList(`test ${HERMETIC}`, `nonhermetic-test host-root ${NEEDS_ROOT}`);

    // When
    const result = accept(bazel, ["--capabilities", "host-root", list]);

    // Then
    expect(bazel.callsOf("test").flat()).toContain(NEEDS_ROOT);
    expect(result.status).toBe(1);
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

describe("bazel-capabilities.sh", () => {
  test("a host without tmux, ssh and ripgrep is told which tools are missing", () => {
    // Given
    const anEmptyPath = mkdtempSync(join(tmpdir(), "no-tools-"));

    // When
    const result = run(CAPABILITIES, ["require", "host-tools"], { PATH: anEmptyPath });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toMatch(/tmux[^]*ssh[^]*rg/);
  });

  test("a capability that needs no host tool is available on any host", () => {
    // Given
    const anEmptyPath = mkdtempSync(join(tmpdir(), "no-tools-"));

    // When
    const result = run(CAPABILITIES, ["require", "host-root", "cgroups"], { PATH: anEmptyPath });

    // Then
    expect(result.status).toBe(0);
  });
});

describe("the Bazel check", () => {
  const workflow = readFileSync(join(ROOT, ".github", "workflows", "bazel.yml"), "utf8");

  test("offers host-tools, host-root and cgroups", () => {
    expect(workflow).toMatch(/bazel-acceptance\.sh[^\n]*--capabilities host-tools,host-root,cgroups/);
  });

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
      "packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs",
      "packages/tddy-worktree-service/tests/target_worktree_actions_acceptance.rs",
      "packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs",
    );

    // Then
    expect(excluded).toEqual([]);
  });
});
