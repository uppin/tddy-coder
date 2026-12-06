/**
 * The page's side of an app debug eval (`#app-debug` n3, decision D2): the operator's approval in
 * this window, then running exactly the approved script as an async function and settling it.
 *
 * - `approve` asks the operator (through `ask`, the approval modal) unless the window is framed,
 *   which denies at once; one approval may wait at a time.
 * - `expectRun` records a `RunApprovedEval` that arrived for an approved prompt.
 * - `runApproved` is the only way code runs: it refuses a request id that is not an approved,
 *   pending run. The browser runs `runApprovedScript`; Tddy Desktop's native evaluation (n5) calls
 *   `runApproved` with the function it compiled outside the page's CSP.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md.
 */

/** A settled script: its value as JSON, or its error's message. */
export type EvalOutcome = { readonly kind: "value"; readonly json: string } | { readonly kind: "error"; readonly message: string };

/** The largest result answered, in characters of JSON. */
export const EVAL_RESULT_CAP = 64 * 1024;

/** What the approval prompt shows. */
export interface EvalPrompt {
  readonly script: string;
  readonly sessionId: string;
  readonly sessionName: string;
  readonly projectId: string;
  readonly principal: string;
}

export interface EvalRunnerOptions {
  /** Show the prompt; resolves with the operator's decision. */
  readonly ask: (prompt: EvalPrompt) => Promise<boolean>;
  /** True when this window is not inside a frame. */
  readonly isTopLevel: () => boolean;
}

export interface EvalRunner {
  /** The operator's decision for the prompt under `approvalRequestId`. */
  approve(approvalRequestId: string, prompt: EvalPrompt): Promise<boolean>;
  /** A `RunApprovedEval` arrived as `runRequestId` for the prompt approved as `approvalRequestId`. */
  expectRun(runRequestId: string, approvalRequestId: string): void;
  /** Run `fn` as the approved, pending run `runRequestId`; refused otherwise. */
  runApproved(runRequestId: string, fn: () => unknown): Promise<EvalOutcome>;
  /** The browser path: compile the approved script as an async function body and run it. */
  runApprovedScript(runRequestId: string): Promise<EvalOutcome>;
}

export function createEvalRunner(options: EvalRunnerOptions): EvalRunner {
  void options;
  // TODO(eval-browser): implement
  throw new Error("TODO(eval-browser): implement createEvalRunner");
}
