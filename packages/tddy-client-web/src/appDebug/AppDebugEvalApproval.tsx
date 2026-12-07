/**
 * The eval approval prompt (`#app-debug` n3, decision D2, threats T7 and T8): the full script, the
 * session and project asking, the principal, and a warning that the script runs with the operator's
 * sign-in. **Deny** is focused; no decision within `timeoutMs` (60 s) is a denial; a framed window
 * denies at once without showing anything.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md.
 */

import { useEffect, useRef, type JSX } from "react";

import type { EvalPrompt } from "./evalRunner";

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
  const {
    prompt,
    onDecision,
    timeoutMs = APP_DEBUG_EVAL_APPROVAL_TIMEOUT_MS,
    isTopLevel = () => window.top === window,
  } = props;
  const topLevel = isTopLevel();
  const settled = useRef(false);
  const denyButton = useRef<HTMLButtonElement>(null);

  const decide = (approved: boolean) => {
    if (settled.current) return;
    settled.current = true;
    onDecision(approved);
  };

  useEffect(() => {
    if (!topLevel) {
      decide(false);
      return;
    }
    const timer = setTimeout(() => decide(false), timeoutMs);
    return () => clearTimeout(timer);
    // The prompt decides once, from its own mount: the prompt and the clock it was shown with.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    denyButton.current?.focus();
  }, []);

  if (!topLevel) return null;

  return (
    <div role="dialog" data-testid={APP_DEBUG_EVAL_APPROVAL_TEST_IDS.dialog}>
      <p>
        A session&apos;s agent asks to run a script in this window. The script runs with{" "}
        <strong>your sign-in</strong>.
      </p>
      <pre data-testid={APP_DEBUG_EVAL_APPROVAL_TEST_IDS.script}>{prompt.script}</pre>
      <p data-testid={APP_DEBUG_EVAL_APPROVAL_TEST_IDS.session}>
        {prompt.sessionName} ({prompt.projectId}) · {prompt.sessionId} · {prompt.principal}
      </p>
      <p data-testid={APP_DEBUG_EVAL_APPROVAL_TEST_IDS.warning}>
        This script runs with your sign-in — approving grants it your authority in this dashboard.
      </p>
      <button type="button" data-testid={APP_DEBUG_EVAL_APPROVAL_TEST_IDS.run} onClick={() => decide(true)}>
        Run
      </button>
      <button
        type="button"
        ref={denyButton}
        data-testid={APP_DEBUG_EVAL_APPROVAL_TEST_IDS.deny}
        onClick={() => decide(false)}
      >
        Deny
      </button>
    </div>
  );
}
