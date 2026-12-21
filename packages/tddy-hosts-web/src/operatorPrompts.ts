/**
 * The operator's prompts, read from and answered through the prompt store on the daemon that serves
 * this page (`#vault-prompt` 2/5) — over the page's own `/rpc` (`useHttpClient`), which in Tddy
 * Desktop is the in-process bridge.
 *
 * Nothing here encrypts: the answer is plaintext over the local link, and the serving daemon takes
 * it from there. A page that is not on the daemon's machine is told so (`local: false`) and offers
 * no field — the store would refuse the answer.
 *
 * This node routes **every** prompt here — the serving daemon's own and every peer's
 * (`#vault-prompt` 4/5).
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md
 */

import { useEffect, useState } from "react";
import { isThisMachineOrigin, tddyDebug, useHttpClient } from "tddy-client-web";
import type { HostPromptKind, HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { OperatorPromptService, type OperatorPrompt } from "tddy-client-web/gen/operator_prompts_pb";
import { operatorPromptKeyOf, type OperatorPromptKey } from "tddy-client-web";

const dbg = tddyDebug("tddy:hosts");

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
  /**
   * A peer's prompt only: the key the serving daemon encrypts under. Carried from the store,
   * never computed: the browser displays its fingerprint and confirms it, nothing more.
   */
  readonly key: OperatorPromptKey;
}

/** The store's wire prompt, as a view. `expires_at` rides a bigint; the view carries millis. */
function toView(prompt: OperatorPrompt): OperatorPromptView {
  return {
    promptId: prompt.promptId,
    daemonInstanceId: prompt.daemonInstanceId,
    kind: prompt.kind,
    subject: prompt.subject,
    expiresAtUnixMs: Number(prompt.expiresAtUnixMs),
    sessionId: prompt.sessionId,
    operation: prompt.operation,
    key: operatorPromptKeyOf(prompt),
  };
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
  const client = useHttpClient(OperatorPromptService);
  const [prompts, setPrompts] = useState<readonly OperatorPromptView[]>([]);

  useEffect(() => {
    if (!active) {
      // A question nobody is acting on must not linger: it belongs to the feed that raised it.
      setPrompts([]);
      return;
    }
    setPrompts([]);
    const aborter = new AbortController();
    void (async () => {
      try {
        for await (const update of client.streamOperatorPrompts(
          { sessionToken },
          { signal: aborter.signal },
        )) {
          const change = update.update;
          if (change.case === "issued") {
            const shown = toView(change.value);
            // Replaced in place on a re-issue: after the operator releases a peer's changed key
            // the store issues that peer's outstanding prompts again, now matching, and the
            // dialog learns they may be answered.
            setPrompts((current) =>
              current.some((prompt) => prompt.promptId === shown.promptId)
                ? current.map((prompt) => (prompt.promptId === shown.promptId ? shown : prompt))
                : [...current, shown],
            );
          } else if (change.case === "resolved") {
            setPrompts((current) =>
              current.filter((prompt) => prompt.promptId !== change.value.promptId),
            );
          }
        }
      } catch (error) {
        // Our own teardown is not a failure: it is the unmount (or the end of an add) closing a
        // feed that may never have carried a frame.
        if (!aborter.signal.aborted) dbg("useOperatorPrompts: prompt store feed ended", error);
      }
    })();
    return () => aborter.abort();
  }, [client, sessionToken, active]);

  return prompts;
}

/** What answering a prompt came to. */
export interface OperatorPromptAnswerResult {
  readonly accepted: boolean;
  /** Why it was refused; empty when accepted. */
  readonly rejectionReason: string;
}

/** What releasing a peer's changed key came to. */
export interface OperatorPromptConfirmResult {
  readonly released: boolean;
  /** Why the confirmation was not taken; empty when taken. */
  readonly rejectionReason: string;
}

export interface OperatorPromptAnswering {
  /** Whether this page is on the daemon's machine, so an answer typed here will be taken. */
  readonly local: boolean;
  /**
   * Send `secret` as `prompt`'s answer, in plaintext over the local link. A string is encoded as
   * text; bytes go as they are, for a structured answer such as a desktop's credentials.
   */
  readonly answer: (
    prompt: OperatorPromptView,
    secret: string | Uint8Array,
  ) => Promise<OperatorPromptAnswerResult>;
  /** Turn `prompt` down: the operation waiting on it stops at once. */
  readonly decline: (prompt: OperatorPromptView) => Promise<void>;
  /**
   * Confirm `prompt`'s changed peer key, step 1 then 2: the store pins the new key only after
   * both, after which the prompt may be answered.
   */
  readonly confirm: (prompt: OperatorPromptView, step: 1 | 2) => Promise<OperatorPromptConfirmResult>;
}

/**
 * Answer and decline the operator's prompts through the serving daemon's store.
 *
 * @param sessionToken the operator's own sign-in.
 * @param origin the page's origin; defaults to `window.location.origin`.
 */
export function useOperatorPromptAnswer(sessionToken: string, origin?: string): OperatorPromptAnswering {
  const client = useHttpClient(OperatorPromptService);
  const local = isThisMachineOrigin(origin ?? window.location.origin);

  const answer = async (
    prompt: OperatorPromptView,
    secret: string | Uint8Array,
  ): Promise<OperatorPromptAnswerResult> => {
    const response = await client.answerOperatorPrompt({
      sessionToken,
      daemonInstanceId: prompt.daemonInstanceId,
      promptId: prompt.promptId,
      answer: typeof secret === "string" ? new TextEncoder().encode(secret) : secret,
    });
    return { accepted: response.accepted, rejectionReason: response.rejectionReason };
  };

  const decline = async (prompt: OperatorPromptView): Promise<void> => {
    await client.declineOperatorPrompt({
      sessionToken,
      daemonInstanceId: prompt.daemonInstanceId,
      promptId: prompt.promptId,
    });
  };

  const confirm = async (
    prompt: OperatorPromptView,
    step: 1 | 2,
  ): Promise<OperatorPromptConfirmResult> => {
    const response = await client.confirmPeerHostKey({
      sessionToken,
      daemonInstanceId: prompt.daemonInstanceId,
      fingerprint: prompt.key.fingerprint,
      step,
    });
    return { released: response.released, rejectionReason: response.rejectionReason };
  };

  return { local, answer, decline, confirm };
}

/**
 * Confirm a peer's changed prompt key through the store, once per press: step 1, then step 2.
 *
 * The store pins the new key only after both, after which the re-issued prompt reads matchable
 * again. One dialog owns one count per prompt; a press that the store refuses to take still counts,
 * because a retry of the same step releases nothing either.
 */
export function usePeerKeyConfirmation(
  answering: Pick<OperatorPromptAnswering, "confirm">,
): (prompt: OperatorPromptView) => Promise<OperatorPromptConfirmResult> {
  // How many confirmations this dialog already sent per prompt.
  const [confirmationsSent, setConfirmationsSent] = useState<Record<string, number>>({});
  return async (prompt) => {
    const sent = confirmationsSent[prompt.promptId] ?? 0;
    const step = (sent >= 1 ? 2 : 1) as 1 | 2;
    const result = await answering.confirm(prompt, step);
    setConfirmationsSent({ ...confirmationsSent, [prompt.promptId]: sent + 1 });
    return result;
  };
}
