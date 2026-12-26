import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * `#forcebazel` puts Bazel's result on the pull request (.github/workflows/forcebazel.yml). GitHub
 * leaves a dispatched run's checks out of a pull request's checks, so the workflow posts a commit
 * status. These tests run the workflow's own shell steps, with `gh` replaced by a recorder.
 */

type Step = { name?: string; run?: string };
type Job = { if?: string; permissions?: Record<string, string>; steps: Step[] };
type Workflow = { on: Record<string, unknown>; permissions?: Record<string, string>; jobs: Record<string, Job> };

const forcebazel = Bun.YAML.parse(
  readFileSync(join(import.meta.dir, "..", ".github", "workflows", "forcebazel.yml"), "utf8"),
) as Workflow;

const HEAD = "41578458ca320b12d49b3e735748efcd15f5cc95";

/** Runs a step's script; `gh` answers `reads` when asked for data, and every call that writes is returned. */
function whatItWrites(job: string, step: string, { reads, env = {} }: { reads: string; env?: Record<string, string> }) {
  const script = forcebazel.jobs[job].steps.find(({ name }) => name === step)?.run;
  expect(script).toBeDefined();
  const recorder = `gh() { case "$*" in *"-X POST"*|"workflow run"*) echo "WRITE $*" ;; *) echo '${reads}' ;; esac; }\n`;
  const { exitCode, stdout } = Bun.spawnSync(["bash", "-c", recorder + script], {
    env: { PATH: process.env.PATH ?? "", REPO: "o/r", GITHUB_SERVER_URL: "https://github.com", ...env },
  });
  expect(exitCode).toBe(0);
  return stdout.toString().split("\n").filter((line) => line.startsWith("WRITE "));
}

const theEndOfRun = (id: string, conclusion: string, newest = id) =>
  whatItWrites("report", "Post the result on the commit", {
    reads: newest,
    env: { RUN_ID: id, RUN_URL: `https://github.com/o/r/actions/runs/${id}`, SHA: HEAD, CONCLUSION: conclusion },
  });

describe("#forcebazel shows Bazel's result on the pull request", () => {
  test("the request dispatches Bazel on the branch, then marks its head commit pending", () => {
    const writes = whatItWrites("forcebazel", "Dispatch Bazel on the PR head", {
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
    ["timed_out", "failure"],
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

  test("only dispatched runs off the default branch are reported, whatever bazel.yml the branch has", () => {
    expect(forcebazel.on.workflow_run).toEqual({ workflows: ["Bazel"], types: ["completed"] });
    expect(forcebazel.jobs.report.if).toContain("github.event.workflow_run.event == 'workflow_dispatch'");
    expect(forcebazel.jobs.report.if).toContain("head_branch != github.event.repository.default_branch");
  });

  test("each job holds only what it needs", () => {
    expect(forcebazel.permissions).toEqual({ contents: "read" });
    expect(forcebazel.jobs.forcebazel.permissions).toEqual({
      actions: "write",
      "pull-requests": "write",
      statuses: "write",
      contents: "read",
    });
    expect(forcebazel.jobs.report.permissions).toEqual({ actions: "read", statuses: "write" });
  });
});
