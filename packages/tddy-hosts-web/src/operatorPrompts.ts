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

import { useEffect, useState } from "react";
import { isThisMachineOrigin, tddyDebug, useHttpClient } from "tddy-client-web";
import type { HostPromptKind, HostPromptOperation } from "tddy-client-web/gen/host_pb";
import {
  OperatorPromptService,
  type OperatorPrompt,
} from "tddy-client-web/gen/operator_prompts_pb";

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
            setPrompts((current) =>
              current.some((prompt) => prompt.promptId === shown.promptId)
                ? current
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
  const client = useHttpClient(OperatorPromptService);
  const local = isThisMachineOrigin(origin ?? window.location.origin);

  const answer = async (
    prompt: OperatorPromptView,
    secret: string,
  ): Promise<OperatorPromptAnswerResult> => {
    const response = await client.answerOperatorPrompt({
      sessionToken,
      daemonInstanceId: prompt.daemonInstanceId,
      promptId: prompt.promptId,
      answer: new TextEncoder().encode(secret),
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

  return { local, answer, decline };
}
