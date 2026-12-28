import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * `master` gets a commit every few minutes, and testing one can take longer. When a newer commit is ready to be tested,
 * it takes over: the lint and test shards of the older one are cancelled, since the newer run covers its changes too.
 * What compiles is never cancelled, because only a finished compile job saves the cache on `master`.
 *
 * So a red run on `master` can be about any commit since the last run that passed, and says which ones.
 */

type Step = { name?: string; run?: string; env?: Record<string, string> };
type Job = {
  concurrency?: { group: string; "cancel-in-progress": unknown };
  outputs?: Record<string, string>;
  steps?: Step[];
};
type Workflow = { concurrency: { group: string; "cancel-in-progress": unknown }; permissions: Record<string, string>; jobs: Record<string, Job> };

const workflow = () => Bun.YAML.parse(readFileSync(join(import.meta.dir, "..", ".github", "workflows", "bazel.yml"), "utf8")) as Workflow;
const job = (key: string): Job => workflow().jobs[key] ?? {};

type Run = { event: "push" | "pull_request" | "workflow_dispatch"; run: number; branch: string; shard?: string };
const A_PUSH: Run = { event: "push", run: 1, branch: "master" };
const THE_NEXT_PUSH: Run = { event: "push", run: 2, branch: "master" };

/** What a setting gives for a run: a plain value as it is, one `${{ … }}` its value, and text its text with each `${{ … }}` filled in. */
function settingFor(setting: unknown, { event, run, branch, shard }: Run) {
  if (typeof setting !== "string") return setting;
  const github = {
    event_name: event,
    run_id: run,
    workflow: "Bazel",
    head_ref: event === "pull_request" ? branch : "",
    ref_name: event === "pull_request" ? "7/merge" : branch,
  };
  const valueOf = (source: string) => {
    // GitHub's expressions have no arithmetic and no `+`: with one, GitHub refuses the whole workflow
    if (/[+*/%?]/.test(source.replace(/'[^']*'/g, ""))) throw new Error(`not a GitHub expression: ${source}`);
    return new Function("github", "matrix", `return ${source};`)(github, { shard });
  };
  const whole = /^\$\{\{((?:(?!\}\}).)*)\}\}$/.exec(setting);
  return whole ? valueOf(whole[1]) : setting.replace(/\$\{\{(.*?)\}\}/g, (_, source: string) => String(valueOf(source)));
}

const groupOf = (of: { concurrency?: { group: string } }, run: Run) => settingFor(of.concurrency?.group ?? `none of run ${run.run}`, run);
const cancels = (of: { concurrency?: { "cancel-in-progress": unknown } }, run: Run) => settingFor(of.concurrency?.["cancel-in-progress"] ?? false, run);

const SHARDS = ["bazel-changed-tests", "bazel-changed-lint"];

describe("a newer commit on master takes over from the one being tested", () => {
  test("two pushes to master run beside each other, so the newer one need not wait for the older one's tests", () => {
    expect(groupOf(workflow(), A_PUSH)).not.toBe(groupOf(workflow(), THE_NEXT_PUSH));
  });

  test("they compile one after the other, and none is cancelled while it compiles", () => {
    // Then
    expect(groupOf(job("bazel-changed"), A_PUSH)).toBe(groupOf(job("bazel-changed"), THE_NEXT_PUSH));
    expect(cancels(job("bazel-changed"), THE_NEXT_PUSH)).toBe(false);
  });

  test.each(SHARDS)("a shard of %s cancels the same shard of the older run, and no other", (key) => {
    // Given
    const older = { ...A_PUSH, shard: "1of6" };
    const newer = { ...THE_NEXT_PUSH, shard: "1of6" };

    // Then
    expect(groupOf(job(key), newer)).toBe(groupOf(job(key), older));
    expect(cancels(job(key), newer)).toBe(true);
    expect(groupOf(job(key), { ...newer, shard: "2of6" })).not.toBe(groupOf(job(key), older));
  });

  test("the lint, the tests and the compiling never cancel each other", () => {
    const groups = ["bazel-changed", ...SHARDS].map((key) => groupOf(job(key), { ...A_PUSH, shard: "1of6" }));

    expect(new Set(groups).size).toBe(3);
  });

  test("the results of a cancelled shard are kept, so the newer run repeats only what was not done", () => {
    for (const key of SHARDS) {
      const save = (job(key).steps ?? []).find((step) => step.name === "Keep the results for later runs") as { if?: string } | undefined;
      expect(save?.if).toBe("${{ always() && steps.work.outcome != 'skipped' }}");
    }
  });
});

describe("the runs that are not pushes to master", () => {
  const A_PULL_REQUEST: Run = { event: "pull_request", run: 3, branch: "feature" };
  const ITS_NEXT_PUSH: Run = { event: "pull_request", run: 4, branch: "feature" };
  const BY_HAND: Run = { event: "workflow_dispatch", run: 5, branch: "master" };

  test("a push to a pull request cancels the whole run before it", () => {
    expect(groupOf(workflow(), ITS_NEXT_PUSH)).toBe(groupOf(workflow(), A_PULL_REQUEST));
    expect(cancels(workflow(), ITS_NEXT_PUSH)).toBe(true);
  });

  test("a run by hand on master cancels no push to master", () => {
    expect(groupOf(workflow(), BY_HAND)).not.toBe(groupOf(workflow(), A_PUSH));
  });

  test.each(["bazel-changed", ...SHARDS])("%s of one pull request never waits for another's, nor for master's", (key) => {
    // When
    const groups = [A_PULL_REQUEST, { ...A_PULL_REQUEST, run: 6, branch: "other" }, BY_HAND, A_PUSH].map((run) => groupOf(job(key), { ...run, shard: "1of6" }));

    // Then
    expect(new Set(groups).size).toBe(4);
  });
});

/** The three result jobs share this step. */
const resultStep = () => (job("rust-tests").steps ?? [])[0];

/**
 * Runs the step that reports a check, with GitHub answered by a stand-in: `tip` is master's newest commit, and the
 * comparison of two commits is `commits`, one line each.
 */
function report(env: Record<string, string>, { tip = "newest", commits = "aaa1111 first\nbbb2222 second" } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "rust-check-"));
  try {
    mkdirSync(join(dir, "bin"));
    writeFileSync(
      join(dir, "bin", "gh"),
      `#!/bin/sh\necho "$*" >> "${dir}/asked"\ncase "$*" in\n  *compare/*) printf '%s\\n' "$COMMITS" ;;\n  *commits/master*) echo "$TIP" ;;\n  *) echo "unexpected: gh $*" >&2; exit 9 ;;\nesac\n`,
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
        TIP: tip,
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

describe("a run that was taken over is not red", () => {
  test.each([
    ["its shards were cancelled", { BUILD: "success", OUTCOME: "cancelled" }],
    ["it was cancelled while it waited to compile", { BUILD: "cancelled", OUTCOME: "skipped", SCOPE: "" }],
  ])("%s, and master has a newer commit", (_, env) => {
    // When
    const { status, stdout, summary } = report(env, { tip: "newer" });

    // Then: GitHub still ends the run as cancelled, so the next selection does not start from it
    expect(status).toBe(0);
    expect(stdout).toContain("::notice::");
    expect(stdout).toContain("newer");
    expect(summary).toBe("");
  });

  test("a shard cancelled on the newest commit is red: it hung until its time limit, and nothing tests it again", () => {
    expect(report({ OUTCOME: "cancelled" }, { tip: "newest" }).status).toBe(1);
  });

  test("a shard that failed before the newer commit took over stays red", () => {
    expect(report({ OUTCOME: "failure" }, { tip: "newer" }).status).toBe(1);
  });

  test("a cancelled run of a pull request stays as it is", () => {
    expect(report({ ...ON_A_PULL_REQUEST, OUTCOME: "cancelled" }, { tip: "newer" }).status).toBe(1);
  });
});
