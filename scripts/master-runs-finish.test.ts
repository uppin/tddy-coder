import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");

type Workflow = {
  on?: { push?: { branches?: string[] } | null } | string | string[];
  concurrency?: { group?: string; "cancel-in-progress"?: boolean | string };
};

/** Every workflow a push to master starts, by file name. */
function workflowsOnMaster(): [string, Workflow][] {
  return readdirSync(WORKFLOWS)
    .filter((file) => file.endsWith(".yml"))
    .map((file): [string, Workflow] => [
      file,
      Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow,
    ])
    .filter(
      ([, { on }]) =>
        typeof on === "object" && !Array.isArray(on) && on.push?.branches?.includes("master"),
    );
}

describe("a workflow that runs on master", () => {
  test("is one of the five that decide whether master is green", () => {
    expect(workflowsOnMaster().map(([file]) => file)).toEqual(
      expect.arrayContaining(["bazel.yml", "ci.yml", "storybook.yml", "vm-tests.yml", "web.yml"]),
    );
  });

  test.each(workflowsOnMaster())("%s cancels only a pull request's superseded run", (_, workflow) => {
    // A merge during a master run must not cancel it: under steady merges master would never
    // complete a run, and nobody could say that it is green.
    expect(workflow.concurrency?.group).toContain("github.head_ref || github.ref_name");
    expect(workflow.concurrency?.["cancel-in-progress"]).toBe(
      "${{ github.event_name == 'pull_request' }}",
    );
  });
});
