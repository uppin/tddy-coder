import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `master` gets a commit every few minutes, and testing one can take longer. A run that has started finishes, whatever
 * is pushed meanwhile: if newer commits cancelled it, a busy `master` would never have a result. Of the runs that wait,
 * GitHub keeps the newest, and that one covers the commits whose runs it replaced.
 *
 * So a red run on `master` can be about any commit since the last run that passed, and says which ones.
 */

type Step = { name?: string; run?: string; env?: Record<string, string> };
type Job = {
  concurrency?: { group: string; "cancel-in-progress": unknown };
  outputs?: Record<string, string>;
  steps?: Step[];
};
type Workflow = { on: Record<string, unknown>; concurrency: { group: string; "cancel-in-progress": unknown }; permissions: Record<string, string>; jobs: Record<string, Job> };

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");
const workflowIn = (file: string) => Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow;
const workflow = () => workflowIn("bazel.yml");
const job = (key: string): Job => workflow().jobs[key] ?? {};

type Run = { event: "push" | "pull_request" | "workflow_dispatch"; run: number; branch: string; shard?: string };
const A_PUSH: Run = { event: "push", run: 1, branch: "master" };
const THE_NEXT_PUSH: Run = { event: "push", run: 2, branch: "master" };

/** What a setting gives for a run: a plain value as it is, one `${{ … }}` its value, and text its text with each `${{ … }}` filled in. */
function settingFor(setting: unknown, { event, run, branch, shard }: Run) {
  if (typeof setting !== "string") return setting;
  const github = {
    event: { inputs: {} },
    event_name: event,
    run_id: run,
    workflow: "Bazel",
    head_ref: event === "pull_request" ? branch : "",
    ref_name: event === "pull_request" ? "7/merge" : branch,
  };
  const format = (text: string, value: unknown) => text.replace("{0}", String(value));
  const valueOf = (source: string) => {
    // GitHub's expressions have no arithmetic and no `+`: with one, GitHub refuses the whole workflow
    if (/[+*/%?]/.test(source.replace(/'[^']*'/g, ""))) throw new Error(`not a GitHub expression: ${source}`);
    return new Function("github", "matrix", "format", `return ${source};`)(github, { shard }, format);
  };
  const whole = /^\$\{\{((?:(?!\}\}).)*)\}\}$/.exec(setting);
  return whole ? valueOf(whole[1]) : setting.replace(/\$\{\{(.*?)\}\}/g, (_, source: string) => String(valueOf(source)));
}

const groupOf = (of: { concurrency?: { group: string } }, run: Run) => settingFor(of.concurrency?.group ?? `none of run ${run.run}`, run);
const cancels = (of: { concurrency?: { "cancel-in-progress": unknown } }, run: Run) => settingFor(of.concurrency?.["cancel-in-progress"] ?? false, run);

/** Every workflow that tests a push to master; vm-tests.yml is switched off. */
const TESTS_MASTER = readdirSync(WORKFLOWS).filter((file) => file !== "vm-tests.yml" && "push" in (workflowIn(file).on ?? {}));

describe("a run on master that has started finishes", () => {
  test("the workflows that test master are the four this file knows", () => {
    expect(TESTS_MASTER.sort()).toEqual(["bazel-web.yml", "bazel.yml", "ci.yml", "release-e2e.yml"]);
  });

  test.each(TESTS_MASTER)("the next push does not cancel a run of %s, it waits for it", (file) => {
    expect(groupOf(workflowIn(file), THE_NEXT_PUSH)).toBe(groupOf(workflowIn(file), A_PUSH));
    expect(cancels(workflowIn(file), THE_NEXT_PUSH)).toBe(false);
  });

  test.each(TESTS_MASTER)("no job of %s has a rule of its own that cancels it on master", (file) => {
    // When
    const cancelling = Object.entries(workflowIn(file).jobs).filter(([, of]) => cancels(of, { ...THE_NEXT_PUSH, shard: "1of6" }));

    // Then
    expect(cancelling.map(([key]) => key)).toEqual([]);
  });
});

describe("the runs that are not pushes to master", () => {
  const A_PULL_REQUEST: Run = { event: "pull_request", run: 3, branch: "feature" };
  const ITS_NEXT_PUSH: Run = { event: "pull_request", run: 4, branch: "feature" };
  const BY_HAND: Run = { event: "workflow_dispatch", run: 5, branch: "master" };

  test.each(TESTS_MASTER)("a push to a pull request cancels its older run of %s", (file) => {
    expect(groupOf(workflowIn(file), ITS_NEXT_PUSH)).toBe(groupOf(workflowIn(file), A_PULL_REQUEST));
    expect(cancels(workflowIn(file), ITS_NEXT_PUSH)).toBe(true);
  });

  test.each(TESTS_MASTER)("a run of %s by hand on master cancels no push to master", (file) => {
    expect(groupOf(workflowIn(file), BY_HAND)).not.toBe(groupOf(workflowIn(file), A_PUSH));
  });
});

/** The three result jobs share this step. */
const resultStep = () => (job("rust-tests").steps ?? [])[0];

/**
 * Runs the step that reports a check, with GitHub answered by a stand-in: the comparison of two commits is `commits`,
 * one line each, and any other question fails.
 */
function report(env: Record<string, string>, { commits = "aaa1111 first\nbbb2222 second" } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "rust-check-"));
  try {
    mkdirSync(join(dir, "bin"));
    writeFileSync(
      join(dir, "bin", "gh"),
      `#!/bin/sh\necho "$*" >> "${dir}/asked"\ncase "$*" in\n  *compare/*) printf '%s\\n' "$COMMITS" ;;\n  *) echo "unexpected: gh $*" >&2; exit 9 ;;\nesac\n`,
      { mode: 0o755 },
    );
    writeFileSync(join(dir, "summary"), "");
    writeFileSync(join(dir, "asked"), "");
    const { status, stdout } = spawnSync("bash", ["-e", "-c", resultStep()?.run ?? "exit 99"], {
      encoding: "utf8",
      env: {
        PATH: `${join(dir, "bin")}:/usr/bin:/bin`,
        GITHUB_STEP_SUMMARY: join(dir, "summary"),
        GITHUB_SERVER_URL: "https://github.com",
        GITHUB_REPOSITORY: "o/r",
        GITHUB_EVENT_NAME: "push",
        GITHUB_REF: "refs/heads/master",
        GITHUB_SHA: "newest",
        COMMITS: commits,
        BUILD: "success",
        SCOPE: "changed",
        SINCE: "passed",
        ...env,
      },
    });
    return { status, stdout, summary: readFileSync(join(dir, "summary"), "utf8"), asked: readFileSync(join(dir, "asked"), "utf8") };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const ON_A_PULL_REQUEST = { GITHUB_EVENT_NAME: "pull_request", GITHUB_REF: "refs/pull/7/merge", SINCE: "" };

describe("a red check on master says which commits it can be about", () => {
  test("the summary names the range since the last commit that passed, links it, and lists its commits", () => {
    // When
    const { status, summary } = report({ OUTCOME: "failure" });

    // Then
    expect(status).toBe(1);
    expect(summary).toContain("passed..newest");
    expect(summary).toContain("https://github.com/o/r/compare/passed...newest");
    expect(summary).toContain("aaa1111 first");
    expect(summary).toContain("bbb2222 second");
  });

  test("the error of the check names the range too", () => {
    expect(report({ OUTCOME: "failure" }).stdout).toMatch(/^::error::.*passed\.\.newest/m);
  });

  test("a failed build names it as well", () => {
    expect(report({ BUILD: "failure", OUTCOME: "skipped" }).summary).toContain("passed..newest");
  });

  test("when no earlier run is known to have passed, it says so and asks for no comparison", () => {
    // When
    const { status, summary, asked } = report({ OUTCOME: "failure", SINCE: "" });

    // Then
    expect(status).toBe(1);
    expect(summary).toContain("no earlier commit is known to have passed");
    expect(asked).not.toContain("compare/");
  });

  test("a check that passes, and a red pull request, name no range and ask GitHub nothing", () => {
    for (const env of [{ OUTCOME: "success" }, { ...ON_A_PULL_REQUEST, OUTCOME: "failure" }]) {
      const { summary, asked } = report(env);
      expect(summary).toBe("");
      expect(asked).toBe("");
    }
  });

  test("the range starts where the selection of the run started", () => {
    // When
    const select = (job("bazel-changed").steps ?? []).find((step) => /bazel-affected\.ts/.test(step.run ?? ""))?.run ?? "";

    // Then
    expect(select).toContain('echo "since=$passed" >> "$GITHUB_OUTPUT"');
    expect(job("bazel-changed").outputs?.since).toBe("${{ steps.scope.outputs.since }}");
    expect(resultStep()?.env?.SINCE).toBe("${{ needs.bazel-changed.outputs.since }}");
    expect(resultStep()?.env?.GH_TOKEN).toBe("${{ github.token }}");
  });
});

describe("a job of a run on master that ended as cancelled", () => {
  test.each([
    ["a shard", { BUILD: "success", OUTCOME: "cancelled" }],
    ["the compile job", { BUILD: "cancelled", OUTCOME: "skipped", SCOPE: "" }],
  ])("%s is red also when master has moved on: no newer commit cancels it, so it hung until its time limit", (_, env) => {
    expect(report(env).status).toBe(1);
  });
});
