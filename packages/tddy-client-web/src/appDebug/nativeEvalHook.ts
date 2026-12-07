/**
 * The page hook Tddy Desktop's native evaluation calls (`#app-debug` n5): `window.__tddyAppDebug`
 * with `runApproved`, installed only while this window is attached and its tools are on. It is a
 * thin door onto the eval runner (n3), which refuses every run id that is not an approved, pending
 * run — so the hook grants nothing a page script could not already do.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-desktop.md.
 */

import type { EvalRunner } from "./evalRunner";

/** The global the native wrapper calls. */
export const NATIVE_EVAL_HOOK = "__tddyAppDebug";

export interface NativeEvalHook {
  runApproved(runRequestId: string, fn: () => unknown): Promise<void>;
}

/**
 * Install the hook on `target` (the window), routing each run through `runner` and handing the
 * settled outcome to `answer`. Returns the uninstall function, which removes the global.
 */
export function installNativeEvalHook(
  target: Record<string, unknown>,
  runner: EvalRunner,
  answer: (runRequestId: string, outcome: Awaited<ReturnType<EvalRunner["runApproved"]>>) => void,
): () => void {
  const hook: NativeEvalHook = {
    runApproved: async (runRequestId, fn) => {
      answer(runRequestId, await runner.runApproved(runRequestId, fn));
    },
  };
  target[NATIVE_EVAL_HOOK] = hook;
  return () => {
    delete target[NATIVE_EVAL_HOOK];
  };
}
