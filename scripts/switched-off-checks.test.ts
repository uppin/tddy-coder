import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { realGitPath } from "./real-git";

/**
 * Since 2026-12-27 CI builds, tests and lints only the changed Rust code (operator). The other checks stay in the workflows and run only in a
 * manual run that asks for them; the plan to bring them back is the todo file below. A PR that switches a check
 * back on takes it out of SWITCHED_OFF here.
 */

const ROOT = join(import.meta.dir, "..");
const PLAN = "docs/dev/todo/2026-12-27-ci-runs-only-the-changed-rust-code.md";
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

type Job = { name?: string; needs?: string | string[]; if?: string; steps?: { id?: string; run?: string }[] };
type Workflow = { on: Record<string, { inputs?: Record<string, { default?: unknown }> } | null>; jobs: Record<string, Job> };
const workflow = (file: string) => Bun.YAML.parse(read(`.github/workflows/${file}`)) as Workflow;

/** The jobs that run only when asked for, by workflow. */
const SWITCHED_OFF: Record<string, string[]> = {
  "bazel.yml": ["bazel-select", "bazel-shard", "bazel-release-check", "bazel-cache", "bazel", "bazel-cache-retention"],
  "ci.yml": Object.keys(workflow("ci.yml").jobs).filter((key) => !["gate", "generated-code"].includes(key)),
  "storybook.yml": ["gate", "build"],
  "web.yml": ["gate", "build", "lint", "tests"],
};

/** Whether a job is off in an ordinary run: by its own condition, or because a job it needs is. */
function isOff(jobs: Record<string, Job>, key: string): boolean {
  const { if: condition = "", needs = [] } = jobs[key];
  if (/^(\$\{\{ )?inputs\.disabled_checks( |$)/.test(condition)) return true;
  // `always()` and `!cancelled()` run a job whose need was skipped.
  return !/always\(\)|!cancelled\(\)/.test(condition) && [needs].flat().some((need) => isOff(jobs, need));
}

describe("the checks that are switched off", () => {
  test.each(Object.entries(SWITCHED_OFF))("%s runs them only in a manual run that asks for them", (file, keys) => {
    // When
    const { on, jobs } = workflow(file);

    // Then
    expect(on.workflow_dispatch?.inputs?.disabled_checks?.default).toBe(false);
    for (const key of keys.filter((key) => key !== "bazel-cache-retention")) expect([key, isOff(jobs, key)]).toEqual([key, true]);
  });

  test("the cache retention job follows the cache job, which saves nothing while it is off", () => {
    expect(workflow("bazel.yml").jobs["bazel-cache-retention"].if).toContain("needs.bazel-cache.outputs.saved == 'true'");
  });

  test("only the changed Rust code with its three checks, and the tests of the CI scripts, run on a pull request or a push", () => {
    // When
    const left = Object.keys(SWITCHED_OFF).flatMap((file) =>
      Object.keys(workflow(file).jobs).filter((key) => !SWITCHED_OFF[file].includes(key)).map((key) => `${file}:${key}`),
    );

    // Then
    expect(left.sort()).toEqual([
      ...["bazel-changed", "bazel-changed-lint", "bazel-changed-retention", "bazel-changed-tests", "gate", "rust-build", "rust-lint", "rust-tests"].map((key) => `bazel.yml:${key}`),
      "ci.yml:gate",
      "ci.yml:generated-code",
    ]);
  });

  test("the tests of the CI scripts wait for the gate to say that a script or a workflow changed", () => {
    // When
    const { gate, "generated-code": scriptTests } = workflow("ci.yml").jobs;

    // Then
    expect(gate.if).toBeUndefined();
    expect(scriptTests.needs).toBe("gate");
    expect(scriptTests.if).toBe("needs.gate.outputs.build == 'true' && (needs.gate.outputs.scripts == 'true' || inputs.disabled_checks)");
  });

  /** What the gate says for a pull request that adds `path`, or for another event. */
  const gateSays = (path: string, event = "pull_request") => {
    const repo = mkdtempSync(join(tmpdir(), "gate-"));
    const env = { PATH: process.env.PATH, HOME: repo, GIT_CONFIG_NOSYSTEM: "1", GITHUB_OUTPUT: join(repo, "..", `${repo.split("/").at(-1)}.out`) };
    const git = (...args: string[]) => {
      const { status, stdout, stderr } = spawnSync(realGitPath(), ["-c", "user.name=t", "-c", "user.email=t@example.com", ...args], { cwd: repo, env, encoding: "utf8" });
      if (status !== 0) throw new Error(stderr);
      return stdout.trim();
    };
    git("init", "-q", "-b", "master");
    git("commit", "-q", "--allow-empty", "-m", "base");
    git("switch", "-q", "-c", "change");
    mkdirSync(join(repo, dirname(path)), { recursive: true });
    writeFileSync(join(repo, path), "x\n");
    git("add", path);
    git("commit", "-q", "-m", "change");
    git("switch", "-q", "master");
    mkdirSync(join(repo, "scripts"), { recursive: true });
    writeFileSync(join(repo, "scripts", "of-another-pull-request.ts"), "x\n");
    git("add", "scripts");
    git("commit", "-q", "-m", "another pull request, merged since");
    git("update-ref", "refs/remotes/origin/master", "master");
    const { run = "" } = (workflow("build-gate.yml").jobs.decide.steps ?? []).find(({ id }) => id === "scripts") ?? {};
    const { status } = spawnSync("bash", ["-c", run], { cwd: repo, env: { ...env, PATH: `${dirname(realGitPath())}:${env.PATH}`, EVENT: event, HEAD: git("rev-parse", "change") } });
    return { status, output: existsSync(env.GITHUB_OUTPUT) ? readFileSync(env.GITHUB_OUTPUT, "utf8") : "" };
  };

  test.each([
    ["scripts/ci-status.sh", "pull_request", "true"],
    [".github/workflows/web.yml", "pull_request", "true"],
    ["packages/tddy-web/scripts/build.ts", "pull_request", "false"],
    ["docs/dev/guides/ci.md", "pull_request", "false"],
    ["docs/dev/guides/ci.md", "push", "true"],
  ])("a change to %s in a %s: scripts=%s", (path, event, scripts) => {
    expect(gateSays(path, event)).toEqual({ status: 0, output: `scripts=${scripts}\n` });
  });

  test("a push to master publishes no snapshot", () => {
    expect(workflow("snapshot.yml").jobs.publish.if).toMatch(/\(\s*false &&\s*github\.event\.workflow_run\.conclusion == 'success'/);
  });

  test("each workflow with something off names the plan to bring it back, and the plan names each workflow", () => {
    // Given
    expect(existsSync(join(ROOT, PLAN))).toBe(true);
    const plan = read(PLAN);

    // Then
    for (const file of [...Object.keys(SWITCHED_OFF), "snapshot.yml"]) {
      expect(read(`.github/workflows/${file}`)).toContain(PLAN);
      expect(plan).toContain(file);
    }
    expect(readdirSync(join(ROOT, ".github/workflows"))).toContain("vm-tests.yml");
    expect(plan).toContain("vm-tests.yml");
  });
});
