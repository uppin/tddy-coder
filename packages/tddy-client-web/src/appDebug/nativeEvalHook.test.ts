/**
 * Unit tests: the page hook Tddy Desktop's native evaluation calls (`#app-debug` n5).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-desktop.md.
 */

import { describe, it, expect } from "bun:test";
import type { EvalOutcome, EvalRunner } from "./evalRunner";
import { installNativeEvalHook, NATIVE_EVAL_HOOK, type NativeEvalHook } from "./nativeEvalHook";

/** A runner that runs only `run-ok`, as an approved pending run. */
function aRunnerApproving(runId: string): EvalRunner {
  return {
    approve: async () => true,
    expectRun: () => {},
    runApprovedScript: async () => ({ kind: "error", message: "not used" }),
    runApproved: async (id, fn): Promise<EvalOutcome> =>
      id === runId ? { kind: "value", json: JSON.stringify(await fn()) } : { kind: "error", message: "not approved" },
  };
}

describe("the native eval hook", () => {
  it("runs an awaiting function through the runner and answers its settled value", async () => {
    // Given the hook installed on a window
    const target: Record<string, unknown> = {};
    const answers: [string, EvalOutcome][] = [];
    installNativeEvalHook(target, aRunnerApproving("run-ok"), (id, outcome) => answers.push([id, outcome]));

    // When the native wrapper calls it with an awaiting function
    await (target[NATIVE_EVAL_HOOK] as NativeEvalHook).runApproved("run-ok", async () => {
      await Promise.resolve();
      return 42;
    });

    // Then the settled value is answered under the run id
    expect(answers).toEqual([["run-ok", { kind: "value", json: "42" }]]);
  });

  it("answers the runner's refusal for a run that was not approved", async () => {
    // Given the hook installed on a window
    const target: Record<string, unknown> = {};
    const answers: [string, EvalOutcome][] = [];
    installNativeEvalHook(target, aRunnerApproving("run-ok"), (id, outcome) => answers.push([id, outcome]));

    // When it is called for another run id
    await (target[NATIVE_EVAL_HOOK] as NativeEvalHook).runApproved("run-forged", () => 1);

    // Then the refusal is what is answered
    expect(answers).toEqual([["run-forged", { kind: "error", message: "not approved" }]]);
  });

  it("removes the global when uninstalled", () => {
    // Given the hook installed
    const target: Record<string, unknown> = {};
    const uninstall = installNativeEvalHook(target, aRunnerApproving("run-ok"), () => {});

    // When it is uninstalled
    uninstall();

    // Then the window no longer carries it
    expect(NATIVE_EVAL_HOOK in target).toBe(false);
  });
});
