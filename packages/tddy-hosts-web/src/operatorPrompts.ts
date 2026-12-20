/**
 * The operator's prompts, read from and answered through the prompt store on the daemon that serves
 * this page (`#vault-prompt` 2/5) — over the page's own `/rpc` (`useHttpClient`), which in Tddy
 * Desktop is the in-process bridge.
 *
 * Nothing here encrypts: the answer is plaintext over the local link, and the serving daemon takes
 * it from there. A page that is not on the daemon's machine is told so (`local: false`) and offers
 * no field — the store would refuse the answer.
 *
 * This node routes the **serving daemon's own** prompts here; another daemon's prompts keep the
 * per-host `useHostPromptAnswer` path until `#vault-prompt` 4/5.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md
 */

import type { HostPromptKind, HostPromptOperation } from "tddy-client-web/gen/host_pb";

/** One prompt waiting on the operator, as the store shows it. */
export interface OperatorPromptView {
  readonly promptId: string;
  readonly daemonInstanceId: string;
  readonly kind: HostPromptKind;
  /** What is being unlocked. Never a secret. */
  readonly subject: string;
  readonly expiresAtUnixMs: number;
  /** The session it is asked for; empty for a host-level operation. */
  readonly sessionId: string;
  readonly operation: HostPromptOperation;
}

/**
 * The operator's outstanding prompts on the serving daemon: primed with what is waiting, then kept
 * current as prompts are issued and resolved — a resolved prompt leaves the list, so the dialog
 * showing it closes.
 *
 * @param sessionToken the operator's own sign-in.
 * @param active subscribe only while a surface can act on a prompt; `false` opens no stream.
 */
export function useOperatorPrompts(sessionToken: string, active = true): readonly OperatorPromptView[] {
  void sessionToken;
  void active;
  throw new Error("TODO(operator-prompt-store): useOperatorPrompts");
}

/** What answering a prompt came to. */
export interface OperatorPromptAnswerResult {
  readonly accepted: boolean;
  /** Why it was refused; empty when accepted. */
  readonly rejectionReason: string;
}

export interface OperatorPromptAnswering {
  /** Whether this page is on the daemon's machine, so an answer typed here will be taken. */
  readonly local: boolean;
  /** Send `secret` as `prompt`'s answer, in plaintext over the local link. */
  readonly answer: (prompt: OperatorPromptView, secret: string) => Promise<OperatorPromptAnswerResult>;
  /** Turn `prompt` down: the operation waiting on it stops at once. */
  readonly decline: (prompt: OperatorPromptView) => Promise<void>;
}

/**
 * Answer and decline the operator's prompts through the serving daemon's store.
 *
 * @param sessionToken the operator's own sign-in.
 * @param origin the page's origin; defaults to `window.location.origin`.
 */
export function useOperatorPromptAnswer(sessionToken: string, origin?: string): OperatorPromptAnswering {
  void sessionToken;
  void origin;
  throw new Error("TODO(operator-prompt-store): useOperatorPromptAnswer");
}
