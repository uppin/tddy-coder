import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * `#forcebazel` puts Bazel's result on the pull request. GitHub leaves a dispatched run's checks out
 * of a pull request's checks, so a commit status carries it: forcebazel.yml posts `pending` when it
 * dispatches, and the last job of the dispatched run (bazel.yml) posts the outcome. These tests run
 * the workflows' own shell steps, with `gh` replaced by a recorder.
 */

type Step = { name?: string; run?: string; env?: Record<string, string> };
type Job = { if?: string; needs?: string | string[]; permissions?: Record<string, string>; steps?: Step[] };
type Workflow = { on: Record<string, unknown>; permissions?: Record<string, string>; jobs: Record<string, Job> };

const workflow = (file: string) =>
  Bun.YAML.parse(readFileSync(join(import.meta.dir, "..", ".github", "workflows", file), "utf8")) as Workflow;

const forcebazel = workflow("forcebazel.yml");
const bazel = workflow("bazel.yml");

const stepOf = (of: Workflow, job: string, step: string) => of.jobs[job]?.steps?.find(({ name }) => name === step);

const HEAD = "41578458ca320b12d49b3e735748efcd15f5cc95";

/** Runs a step's script; `gh` answers `reads` when asked for data, and every call that writes is returned. */
function whatItWrites(
  script: string | undefined,
  { reads, env = {} }: { reads: string; env?: Record<string, string> },
) {
  expect(script).toBeDefined();
  const recorder = `gh() { case "$*" in *"-X POST"*|"workflow run"*) echo "WRITE $*" ;; *) echo '${reads}' ;; esac; }\n`;
  const { exitCode, stdout } = Bun.spawnSync(["bash", "-c", recorder + script], {
    env: { PATH: process.env.PATH ?? "", REPO: "o/r", GITHUB_SERVER_URL: "https://github.com", ...env },
  });
  expect(exitCode).toBe(0);
  return stdout.toString().split("\n").filter((line) => line.startsWith("WRITE "));
}

const theReport = () => stepOf(bazel, "report", "Post the result on the commit");

const theEndOfRun = (id: string, conclusion: string, newest = id) =>
  whatItWrites(theReport()?.run, {
    reads: newest,
    env: { RUN_ID: id, RUN_URL: `https://github.com/o/r/actions/runs/${id}`, SHA: HEAD, CONCLUSION: conclusion },
  });

describe("#forcebazel shows Bazel's result on the pull request", () => {
  test("the request dispatches Bazel on the branch, then marks its head commit pending", () => {
    const writes = whatItWrites(stepOf(forcebazel, "forcebazel", "Dispatch Bazel on the PR head")?.run, {
      reads: `feature/x ${HEAD} false`,
      env: { PR: "7" },
    });

    expect(writes).toHaveLength(2);
    expect(writes[0]).toContain("workflow run bazel.yml --repo o/r --ref feature/x");
    expect(writes[1]).toContain(`repos/o/r/statuses/${HEAD}`);
    expect(writes[1]).toContain("context=Bazel");
    expect(writes[1]).toContain("state=pending");
  });

  test.each([
    ["success", "success"],
    ["failure", "failure"],
    ["cancelled", "failure"],
    ["skipped", "failure"],
  ])("a run that ends in %s is posted as %s, with a link to the run", (conclusion, state) => {
    const [write, ...more] = theEndOfRun("20", conclusion);

    expect(more).toEqual([]);
    expect(write).toContain(`repos/o/r/statuses/${HEAD}`);
    expect(write).toContain("context=Bazel");
    expect(write).toContain(`state=${state} `);
    expect(write).toContain("target_url=https://github.com/o/r/actions/runs/20");
  });

  test("a run that a second request replaced posts nothing", () => {
    expect(theEndOfRun("20", "cancelled", "21")).toEqual([]);
  });

  test("the dispatched run reports itself, last, however it ended, and only off the default branch", () => {
    const report = bazel.jobs.report;

    expect(report.needs).toEqual(["bazel"]);
    expect(report.if).toContain("always()");
    expect(report.if).toContain("github.event_name == 'workflow_dispatch'");
    expect(report.if).toContain("github.ref_name != github.event.repository.default_branch");
    expect(theReport()?.env).toMatchObject({
      SHA: "${{ github.sha }}",
      RUN_ID: "${{ github.run_id }}",
      CONCLUSION: "${{ needs.bazel.result }}",
    });
  });

  test("no workflow waits for the run from outside, which GitHub may not tell it about", () => {
    expect(Object.keys(forcebazel.on)).toEqual(["issue_comment"]);
    expect(Object.keys(forcebazel.jobs)).toEqual(["forcebazel"]);
  });

  test("each job holds only what it needs", () => {
    expect(forcebazel.permissions).toEqual({ contents: "read" });
    expect(forcebazel.jobs.forcebazel.permissions).toEqual({
      actions: "write",
      "pull-requests": "write",
      statuses: "write",
      contents: "read",
    });
    expect(bazel.jobs.report.permissions).toEqual({ actions: "read", statuses: "write" });
    const others = Object.entries(bazel.jobs).filter(([key]) => key !== "report");
    expect(others.filter(([, job]) => job.permissions?.statuses !== undefined)).toEqual([]);
    expect(bazel.permissions).toEqual({ contents: "read", "pull-requests": "read" });
  });
});
