/**
 * The eval approval prompt (`#app-debug` n3, decision D2, threats T7 and T8): the full script, the
 * session and project asking, the principal, and a warning that the script runs with the operator's
 * sign-in. **Deny** is focused; no decision within `timeoutMs` (60 s) is a denial; a framed window
 * denies at once without showing anything.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md.
 */

import type { EvalPrompt } from "tddy-client-web/appDebug/evalRunner";

export const APP_DEBUG_EVAL_APPROVAL_TEST_IDS = {
  dialog: "app-debug-eval-approval",
  script: "app-debug-eval-approval-script",
  session: "app-debug-eval-approval-session",
  warning: "app-debug-eval-approval-warning",
  run: "app-debug-eval-approval-run",
  deny: "app-debug-eval-approval-deny",
} as const;

/** How long the operator has to decide. */
export const APP_DEBUG_EVAL_APPROVAL_TIMEOUT_MS = 60_000;

export interface AppDebugEvalApprovalProps {
  readonly prompt: EvalPrompt;
  /** Called once: true for Run; false for Deny, the timeout, or a framed window. */
  readonly onDecision: (approved: boolean) => void;
  readonly timeoutMs?: number;
  /** True when this window is not inside a frame; defaults to `window.top === window`. */
  readonly isTopLevel?: () => boolean;
}

export function AppDebugEvalApproval(props: AppDebugEvalApprovalProps): JSX.Element | null {
  void props;
  // TODO(eval-browser): implement
  return null;
}
