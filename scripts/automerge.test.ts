import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { allPassed, automerge, type CheckRun, type RequiredCheck } from "./automerge";

/** `scripts/automerge.ts` decides what the comment `#automerge` does. */

const ACTIONS = 15368;
const REQUIRED: RequiredCheck[] = ["Rust build", "Rust lint", "Rust tests"].map((context) => ({ context, integration_id: ACTIONS }));

let id = 0;
const ran = (name: string, conclusion: string | null, app = ACTIONS): CheckRun => ({
  id: ++id,
  name,
  status: conclusion ? "completed" : "in_progress",
  conclusion,
  app: { id: app },
});
const all = (conclusion: string | null) => REQUIRED.map(({ context }) => ran(context, conclusion));

describe("whether the required checks have passed", () => {
  test("yes, when each one succeeded", () => {
    expect(allPassed(REQUIRED, all("success"))).toBe(true);
  });

  test.each(["skipped", "neutral", "failure", "cancelled", "timed_out", null])("no, when one of them is %s", (conclusion) => {
    expect(allPassed(REQUIRED, [...all("success").slice(1), ran("Rust build", conclusion)])).toBe(false);
  });

  test("no, when one of them has not started", () => {
    expect(allPassed(REQUIRED, all("success").slice(1))).toBe(false);
  });

  test("the last run of a check counts, in whatever order they come", () => {
    // Given
    const [draft, ready] = [all("skipped"), all("success")];

    // Then
    expect(allPassed(REQUIRED, [...ready, ...draft])).toBe(true);
    expect(allPassed(REQUIRED, [...ready, ...draft, ran("Rust tests", null)])).toBe(false);
  });

  test("a check of the same name from another app does not count", () => {
    expect(allPassed(REQUIRED, [...all("skipped"), ...REQUIRED.map(({ context }) => ran(context, "success", 1))])).toBe(false);
  });

  test("no, when nothing is required: then there is nothing to go by", () => {
    expect(allPassed([], all("success"))).toBe(false);
  });
});

describe("#automerge", () => {
  const CLEAN = "gh api graphql: gh: Pull request Pull request is in clean status";

  /** GitHub as `gh` shows it: one entry of `reads` per look at the pull request, the last one from then on. */
  const github = (reads: { head?: string; state?: string; runs: CheckRun[]; refuses?: string }[]) => {
    const did: string[] = [];
    let look = -1;
    const now = () => reads[Math.min(look, reads.length - 1)];
    const gh = (...args: string[]) => {
      const command = args.join(" ");
      if (command.startsWith("pr view")) {
        look++;
        return JSON.stringify({ id: "PR_1", state: now().state ?? "OPEN", headRefOid: now().head ?? "head", baseRefName: "master" });
      }
      if (command.includes("/rules/branches/master")) return JSON.stringify(REQUIRED);
      if (command.includes(`/commits/${now().head ?? "head"}/check-runs`)) return now().runs.map((run) => JSON.stringify(run)).join("\n");
      if (command.startsWith("api graphql")) {
        const { refuses } = now();
        if (refuses) throw new Error(refuses);
        did.push(`armed ${args.find((arg) => arg.startsWith("head="))}`);
        return "";
      }
      if (command.startsWith("pr merge")) {
        did.push(command);
        return "";
      }
      throw new Error(`unexpected: gh ${command}`);
    };
    const comment = () => automerge(gh, { repo: "o/r", pr: "7" }, { attempts: 3, wait: async () => {} });
    return { did, comment };
  };

  test("merges the head whose checks have passed", async () => {
    // Given
    const { did, comment } = github([{ runs: all("success") }]);

    // When
    await comment();

    // Then
    expect(did).toEqual(["pr merge 7 --repo o/r --squash --match-head-commit head"]);
  });

  test("arms auto-merge while the checks of the draft are the last ones", async () => {
    // Given: marked ready, and the new run is still compiling
    const { did, comment } = github([{ runs: [...all("skipped"), ran("Compile changed Rust code", null)] }]);

    // When
    await comment();

    // Then
    expect(did).toEqual(["armed head=head"]);
  });

  test("asks again while GitHub takes the skipped checks as passed, and never merges on them", async () => {
    // Given
    const { did, comment } = github([{ runs: all("skipped"), refuses: CLEAN }, { runs: all("skipped"), refuses: CLEAN }, { runs: all("skipped") }]);

    // When
    await comment();

    // Then
    expect(did).toEqual(["armed head=head"]);
  });

  test("goes by the head there is now, not the one a push replaced", async () => {
    // Given
    const { did, comment } = github([{ head: "old", runs: all("skipped"), refuses: CLEAN }, { head: "new", runs: all("success") }]);

    // When
    await comment();

    // Then
    expect(did).toEqual(["pr merge 7 --repo o/r --squash --match-head-commit new"]);
  });

  test("gives up without merging when GitHub never waits", async () => {
    // Given
    const { did, comment } = github([{ runs: all("skipped"), refuses: CLEAN }]);

    // Then
    await expect(comment()).rejects.toThrow("clean status");
    expect(did).toEqual([]);
  });

  test("reports any other refusal at once", async () => {
    // Given
    const { did, comment } = github([{ runs: all(null), refuses: "This pull request is part of a stack" }, { runs: all(null) }]);

    // Then
    await expect(comment()).rejects.toThrow("part of a stack");
    expect(did).toEqual([]);
  });

  test("leaves a merged pull request alone", async () => {
    // Given
    const { did, comment } = github([{ state: "MERGED", runs: [] }]);

    // Then
    expect(await comment()).toBe("#7 is merged already");
    expect(did).toEqual([]);
  });
});

describe("the Automerge workflow", () => {
  type Step = { uses?: string; run?: string; with?: Record<string, unknown> };
  const workflow = Bun.YAML.parse(readFileSync(join(import.meta.dir, "../.github/workflows/automerge.yml"), "utf8")) as { jobs: { automerge: { steps: Step[] } } };
  const { steps } = workflow.jobs.automerge;

  test("leaves the decision to the script, taken from master and not from the pull request", () => {
    // When
    const checkout = steps.findIndex((step) => step.uses?.startsWith("actions/checkout@"));
    const merge = steps.findIndex((step) => step.run?.includes('bun scripts/automerge.ts --repo "$REPO" --pr "$PR"'));

    // Then
    expect(steps[checkout].with).toEqual({ ref: "master", "persist-credentials": false });
    expect(merge).toBeGreaterThan(checkout);
    expect(steps[merge].run).not.toContain("gh pr checks \"$PR\" --repo \"$REPO\" --required");
    expect(steps[merge].run).not.toContain("--auto\n");
  });
});
