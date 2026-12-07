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

/** The error's message, as the page reports it: an Error by its type and message, anything else as stringified. */
function messageOf(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error);
}

export function createEvalRunner(options: EvalRunnerOptions): EvalRunner {
  const { ask, isTopLevel } = options;

  /** The prompt an approval approved, by its request id — the only scripts that may run. */
  const approvedPrompts = new Map<string, EvalPrompt>();
  /** A run that arrived, by its request id: the approval it names, and whether it already ran. */
  const runs = new Map<string, { approvalRequestId: string; used: boolean }>();
  /** The approval waiting for the operator, if any — one per window. */
  let waitingApproval: symbol | null = null;

  async function approve(approvalRequestId: string, prompt: EvalPrompt): Promise<boolean> {
    if (!isTopLevel()) return false;
    if (waitingApproval !== null) return false;
    waitingApproval = Symbol("approval");
    try {
      const approved = await ask(prompt);
      if (approved) approvedPrompts.set(approvalRequestId, prompt);
      return approved;
    } finally {
      waitingApproval = null;
    }
  }

  function expectRun(runRequestId: string, approvalRequestId: string): void {
    runs.set(runRequestId, { approvalRequestId, used: false });
  }

  /** Run `makeFn` as `runRequestId` if that run is approved and still pending, exactly once. */
  async function runOnce(
    runRequestId: string,
    makeFn: (prompt: EvalPrompt) => () => unknown,
  ): Promise<EvalOutcome> {
    const run = runs.get(runRequestId);
    const prompt = run && approvedPrompts.get(run.approvalRequestId);
    if (!run || run.used || !prompt) {
      return {
        kind: "error",
        message: `run ${runRequestId} is not an approved, pending eval run`,
      };
    }
    run.used = true;
    let value: unknown;
    try {
      value = makeFn(prompt)();
    } catch (error) {
      return { kind: "error", message: messageOf(error) };
    }
    let settled: unknown;
    try {
      settled = await value;
    } catch (error) {
      return { kind: "error", message: messageOf(error) };
    }
    const json = JSON.stringify(settled) ?? "null";
    if (json.length > EVAL_RESULT_CAP) {
      return {
        kind: "error",
        message: `the result is ${json.length} characters of JSON, over the ${EVAL_RESULT_CAP} cap`,
      };
    }
    return { kind: "value", json };
  }

  return {
    approve,
    expectRun,
    runApproved: (runRequestId, fn) => runOnce(runRequestId, () => fn),
    async runApprovedScript(runRequestId) {
      return runOnce(runRequestId, (prompt) => {
        const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
        return () => new AsyncFunction(prompt.script)();
      });
    },
  };
}
