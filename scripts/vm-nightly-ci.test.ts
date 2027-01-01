import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The tests that boot guests run once a night and by hand (.github/workflows/vm-tests.yml), in one job that builds with
 * Bazel once: the suites, and the binaries that the last of them installs in a guest. While they fail on master, one
 * issue is open that says so (scripts/vm-nightly-issue.ts).
 */

type Step = { id?: string; name?: string; uses?: string; if?: string; run?: string; env?: Record<string, string> };
type Job = { if?: string; needs?: string | string[]; permissions?: Record<string, string>; steps?: Step[] };

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");
const textOf = (file: string) => readFileSync(join(WORKFLOWS, file), "utf8");
const nightly = () => Bun.YAML.parse(textOf("vm-tests.yml")) as { on: Record<string, unknown>; permissions: Record<string, string>; defaults?: { run?: { shell?: string } }; jobs: Record<string, Job> };
const steps = () => Object.values(nightly().jobs).flatMap((job) => job.steps ?? []);
const indexOf = (pattern: RegExp) => steps().findIndex(({ run }) => pattern.test(run ?? ""));

/** Every run of scripts/bazel-vm-tests.sh, in order. */
const suiteSteps = () => steps().filter(({ run }) => /scripts\/bazel-vm-tests\.sh/.test(run ?? ""));

describe("the VM tests", () => {
  test("start once a night and by hand, and for no pull request and no push", () => {
    // When
    const { on } = nightly();

    // Then
    expect(Object.keys(on).sort()).toEqual(["schedule", "workflow_dispatch"]);
    expect(on.schedule).toEqual([{ cron: expect.stringMatching(/^\d+ [0-5] \* \* \*$/) }]);
  });

  test("are started by no comment: #forcebuild starts what a ready pull request gets", () => {
    expect(textOf("forcebuild.yml")).not.toContain("vm-tests.yml");
  });

  test("run in one job, which waits for no other workflow", () => {
    // When
    const { jobs, permissions } = nightly();

    // Then
    expect(Object.keys(jobs)).toEqual(["vm-tests", "report"]);
    expect(jobs["vm-tests"].needs).toBeUndefined();
    expect(permissions).toEqual({ contents: "read" });
  });

  test("a run on master that passed or failed is tracked in an issue, by a job of its own", () => {
    // When
    const { report, "vm-tests": tests } = nightly().jobs;

    // Then
    expect(report.needs).toBe("vm-tests");
    expect(report.if).toContain("github.ref == 'refs/heads/master'");
    expect(report.if).toContain(`contains(fromJSON('["success", "failure"]'), needs.vm-tests.result)`);
    expect([tests.permissions, report.permissions]).toEqual([undefined, { contents: "read", issues: "write" }]);
    expect(report.steps?.at(-1)?.run).toBe('bun scripts/vm-nightly-issue.ts "$RESULT" "$GITHUB_SHA" "$RUN_URL"');
  });

  test("run the suites a bare cloud image can reach, each with the number of tests that must pass", () => {
    // When
    const suites = suiteSteps().map(({ run }) => /bazel-vm-tests\.sh (\S+) --expect (\d+)/.exec(run ?? "")?.slice(1, 3));

    // Then
    expect(suites).toEqual([
      ["--qemu-img", "81"],
      ["vm_library_acceptance", "1"],
      ["vm_boot_control_acceptance", "6"],
      ["cloud_init_acceptance", "1"],
      ["tddy_image_chain_acceptance", "1"],
    ]);
  });

  test("a suite that fails fails its step, though its output goes through tee", () => {
    // `shell: bash` is what turns `pipefail` on; without it a step is as green as its last command
    expect(suiteSteps().every(({ run }) => /\| tee /.test(run ?? ""))).toBe(true);
    expect(nightly().defaults?.run?.shell).toBe("bash");
  });

  test("a failed suite stops none of the others, and each keeps what its guests wrote", () => {
    // Then
    for (const { if: condition, env } of suiteSteps()) {
      expect(condition).toContain("!cancelled()");
      expect(condition).toContain("steps.ready.outcome == 'success'");
      expect(env?.TDDY_VM_CONSOLE_LOG_DIR).toStartWith("vm-console-logs/");
    }
    expect(new Set(suiteSteps().map(({ env }) => env?.TDDY_VM_CONSOLE_LOG_DIR)).size).toBe(suiteSteps().length);
    expect(steps().find(({ uses }) => uses?.startsWith("actions/upload-artifact"))?.if).toBe("always()");
  });

  test("the suite that installs tddy gets the release binaries of this commit, built and staged before it", () => {
    // When
    const [build, stage, chain] = [/scripts\/bazel-bins\.sh --profile release --set dist /, /scripts\/stage-release-set\.sh /, /tddy_image_chain_acceptance/].map(indexOf);
    const { if: condition, env } = steps()[chain];

    // Then
    expect(build).toBeGreaterThan(-1);
    expect([build, stage, chain]).toEqual([...[build, stage, chain]].sort((a, b) => a - b));
    expect(env?.TDDY_PREBUILT_DIST_DIR).toBe("dist");
    expect(condition).toContain("steps.dist.outcome == 'success'");
    for (const file of ["install", "daemon.yaml.production", "supervisor.yaml.production", "dist/apparmor-tddy-daemon"]) {
      expect(steps()[stage].run).toContain(file);
    }
  });

  test("nothing of it comes from nix or from cargo", () => {
    expect(textOf("vm-tests.yml")).not.toMatch(/\.\/dev\b|nix-action|\bcargo\b/);
  });

  test("no other workflow builds binaries for it", () => {
    for (const file of readdirSync(WORKFLOWS)) expect([file, textOf(file).includes("tddy-dist")]).toEqual([file, false]);
  });
});
