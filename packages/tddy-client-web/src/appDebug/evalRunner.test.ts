/**
 * Tests: the page runs only what the operator approved in this window (`#app-debug` n3, decision
 * D2, threats T7 and T8).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md.
 */

import { describe, it, expect } from "bun:test";
import { createEvalRunner, EVAL_RESULT_CAP, type EvalPrompt } from "./evalRunner";

const A_PROMPT: EvalPrompt = {
  script: "return document.title;",
  sessionId: "session-1",
  sessionName: "fix the drawer",
  projectId: "tddy-coder",
  principal: "agent",
};

/** A runner whose operator answers every prompt with `decision`, recording what they were shown. */
function aRunnerWhereTheOperator(decision: boolean, topLevel = true) {
  const shown: EvalPrompt[] = [];
  const runner = createEvalRunner({
    ask: async (prompt) => {
      shown.push(prompt);
      return decision;
    },
    isTopLevel: () => topLevel,
  });
  return { runner, shown };
}

describe("running approved scripts (acceptance)", () => {
  it("refuses a request id that is not an approved, pending eval", async () => {
    // Given one prompt the operator denied, and one they approved whose run arrived
    const { runner } = aRunnerWhereTheOperator(false);
    await runner.approve("approval-denied", A_PROMPT);
    runner.expectRun("run-of-denied", "approval-denied");
    const approving = aRunnerWhereTheOperator(true).runner;
    await approving.approve("approval-ok", A_PROMPT);
    approving.expectRun("run-ok", "approval-ok");

    // When code is offered under a denied run, an unknown id, and an id already used
    let ran = 0;
    const denied = await runner.runApproved("run-of-denied", () => (ran += 1));
    const unknown = await approving.runApproved("run-never-sent", () => (ran += 1));
    const first = await approving.runApproved("run-ok", () => (ran += 1));
    const replay = await approving.runApproved("run-ok", () => (ran += 1));

    // Then only the approved, pending run executed, exactly once
    expect(ran).toBe(1);
    expect(first).toEqual({ kind: "value", json: "1" });
    for (const refused of [denied, unknown, replay]) expect(refused.kind).toBe("error");
  });
});

describe("running approved scripts (unit)", () => {
  it("denies a prompt in a framed window without asking the operator", async () => {
    // Given a runner in a framed window
    const { runner, shown } = aRunnerWhereTheOperator(true, false);

    // When a prompt arrives
    const approved = await runner.approve("approval-1", A_PROMPT);

    // Then it is denied and nothing was shown
    expect(approved).toBe(false);
    expect(shown).toEqual([]);
  });

  it("refuses a second prompt while one waits for the operator", async () => {
    // Given an operator who has not decided yet
    let decide: (approved: boolean) => void = () => {};
    const runner = createEvalRunner({
      ask: () => new Promise<boolean>((resolve) => (decide = resolve)),
      isTopLevel: () => true,
    });
    const waiting = runner.approve("approval-1", A_PROMPT);

    // When a second prompt arrives
    const second = await runner.approve("approval-2", A_PROMPT);

    // Then it is denied at once, and the first still waits for its decision
    expect(second).toBe(false);
    decide(true);
    expect(await waiting).toBe(true);
  });

  it("settles an awaiting script and reports a rejection by its message", async () => {
    // Given an approved prompt for each of two scripts
    const { runner } = aRunnerWhereTheOperator(true);
    await runner.approve("approval-1", { ...A_PROMPT, script: "await Promise.resolve(); return 6 * 7;" });
    runner.expectRun("run-1", "approval-1");
    await runner.approve("approval-2", { ...A_PROMPT, script: "throw new TypeError('boom');" });
    runner.expectRun("run-2", "approval-2");

    // When each approved script runs as the browser runs it
    const settled = await runner.runApprovedScript("run-1");
    const rejected = await runner.runApprovedScript("run-2");

    // Then the awaited value and the error message come back
    expect(settled).toEqual({ kind: "value", json: "42" });
    expect(rejected).toEqual({ kind: "error", message: "TypeError: boom" });
  });

  it("answers a result over the cap as an error rather than truncating it", async () => {
    // Given an approved run whose value is larger than the cap
    const { runner } = aRunnerWhereTheOperator(true);
    await runner.approve("approval-1", A_PROMPT);
    runner.expectRun("run-1", "approval-1");

    // When it runs
    const outcome = await runner.runApproved("run-1", () => "x".repeat(EVAL_RESULT_CAP + 1));

    // Then the page answers an error naming the cap
    expect(outcome.kind).toBe("error");
    if (outcome.kind === "error") expect(outcome.message).toContain(String(EVAL_RESULT_CAP));
  });
});
