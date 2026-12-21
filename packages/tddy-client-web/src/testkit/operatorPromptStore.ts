/**
 * Test double for **`OperatorPromptService`** — the operator's prompt store on the daemon that
 * serves the UI (`#vault-prompt` 2/5).
 *
 * The real feed stays open as long as the page does, primes itself with the operator's outstanding
 * prompts and then reports each prompt issued and each resolved. The fake does the same: a spec
 * raises a prompt or resolves one at the moment it wants, and reads back every answer and decline it
 * was sent — the answer **in plaintext**, which is what the store takes over the local link.
 *
 * A peer's prompt carries the fingerprint of the key the serving daemon will encrypt its answer
 * under, and how that key stands against the one pinned for the peer (`#vault-prompt` 4/5). A
 * changed key is released by `ConfirmPeerHostKey` step 1 then step 2; on step 2 the fake, like the
 * store, pins the new key and issues that peer's outstanding prompts again as `MATCHES`.
 */

import { create } from "@bufbuild/protobuf";
import { HostPromptKind, HostPromptOperation } from "../gen/host_pb";
import {
  HostKeyStanding,
  OperatorPromptResolution,
  OperatorPromptSchema,
  OperatorPromptService,
  OperatorPromptUpdateSchema,
  type AnswerOperatorPromptRequest,
  type ConfirmPeerHostKeyRequest,
  type DeclineOperatorPromptRequest,
  type OperatorPrompt,
  type OperatorPromptUpdate,
} from "../gen/operator_prompts_pb";

/** One prompt, as a spec states it. */
export interface OperatorPromptFrame {
  readonly promptId: string;
  readonly daemonInstanceId: string;
  readonly subject: string;
  /** Defaults to an SSH key passphrase. */
  readonly kind?: HostPromptKind;
  readonly sessionId?: string;
  readonly operation?: HostPromptOperation;
  /** Defaults to a minute out. */
  readonly expiresAtUnixMs?: number;
  /** A peer's prompt: the fingerprint of the key its answer is encrypted under. */
  readonly hostKeyFingerprint?: string;
  /** A peer's prompt: how its key stands against the pinned one. Defaults to unspecified (own prompt). */
  readonly standing?: HostKeyStanding;
}

/** An answer the store was sent, decoded. */
export interface ReceivedAnswer {
  readonly sessionToken: string;
  readonly daemonInstanceId: string;
  readonly promptId: string;
  /** The answer as the operator typed it. */
  readonly answer: string;
  /** The answer's bytes, for a structured answer such as a desktop's credentials. */
  readonly answerBytes: Uint8Array;
}

/** A `ConfirmPeerHostKey` step the store was sent. */
export interface ReceivedConfirmation {
  readonly daemonInstanceId: string;
  readonly fingerprint: string;
  readonly step: number;
}

export interface OperatorPromptStoreDouble {
  /** The service whose handlers {@link handlers} implement. */
  readonly service: typeof OperatorPromptService;
  /** `OperatorPromptService` handlers, for `anInMemoryRpcBackend().implement(service, handlers)`. */
  readonly handlers: Record<string, unknown>;
  /** Issue a prompt to every open feed (and to any opened later, until it resolves). */
  readonly raise: (frame: OperatorPromptFrame) => void;
  /** Resolve a prompt on every open feed. */
  readonly resolve: (promptId: string, resolution: OperatorPromptResolution) => void;
  /** Every answer the store was sent, in order. */
  readonly answers: () => readonly ReceivedAnswer[];
  /** The prompt ids the store was asked to decline, in order. */
  readonly declines: () => readonly string[];
  /** Every changed-key confirmation step the store was sent, in order. */
  readonly confirmations: () => readonly ReceivedConfirmation[];
  /** How many feeds have been opened. */
  readonly subscriptionCount: () => number;
}

export function anOperatorPromptStore(): OperatorPromptStoreDouble {
  const outstanding = new Map<string, OperatorPrompt>();
  const subscribers: Array<(update: OperatorPromptUpdate) => void> = [];
  const answers: ReceivedAnswer[] = [];
  const declines: string[] = [];
  const confirmations: ReceivedConfirmation[] = [];
  /** The peers whose changed key got its first confirmation, keyed `peer fingerprint`. */
  const confirmedOnce = new Set<string>();
  let subscriptions = 0;

  const publish = (update: OperatorPromptUpdate) => subscribers.forEach((deliver) => deliver(update));

  const resolve = (promptId: string, resolution: OperatorPromptResolution) => {
    const prompt = outstanding.get(promptId);
    if (prompt === undefined) return;
    outstanding.delete(promptId);
    publish(
      create(OperatorPromptUpdateSchema, {
        update: {
          case: "resolved",
          value: { promptId, daemonInstanceId: prompt.daemonInstanceId, resolution },
        },
      }),
    );
  };

  return {
    service: OperatorPromptService,
    handlers: {
      async *streamOperatorPrompts(): AsyncGenerator<OperatorPromptUpdate> {
        subscriptions += 1;
        const queued: OperatorPromptUpdate[] = [...outstanding.values()].map((prompt) =>
          create(OperatorPromptUpdateSchema, { update: { case: "issued", value: prompt } }),
        );
        let wake: () => void = () => undefined;
        subscribers.push((update) => {
          queued.push(update);
          wake();
        });
        // Never returns: the real feed lives as long as the page does.
        for (;;) {
          while (queued.length > 0) yield queued.shift() as OperatorPromptUpdate;
          await new Promise<void>((resolve) => {
            wake = resolve;
          });
        }
      },
      async answerOperatorPrompt(request: AnswerOperatorPromptRequest) {
        answers.push({
          sessionToken: request.sessionToken,
          daemonInstanceId: request.daemonInstanceId,
          promptId: request.promptId,
          answer: new TextDecoder().decode(request.answer),
          answerBytes: request.answer,
        });
        if (!outstanding.has(request.promptId)) {
          return { accepted: false, rejectionReason: "no prompt is waiting on that answer" };
        }
        resolve(request.promptId, OperatorPromptResolution.ANSWERED);
        return { accepted: true, rejectionReason: "" };
      },
      async declineOperatorPrompt(request: DeclineOperatorPromptRequest) {
        declines.push(request.promptId);
        const accepted = outstanding.has(request.promptId);
        resolve(request.promptId, OperatorPromptResolution.DECLINED);
        return { accepted };
      },
      async confirmPeerHostKey(request: ConfirmPeerHostKeyRequest) {
        const { daemonInstanceId, fingerprint, step } = request;
        confirmations.push({ daemonInstanceId, fingerprint, step });
        const change = `${daemonInstanceId} ${fingerprint}`;
        if (step === 1) {
          confirmedOnce.add(change);
          return { released: false, rejectionReason: "" };
        }
        if (step !== 2 || !confirmedOnce.has(change)) {
          return { released: false, rejectionReason: "confirm the new key once before confirming it again" };
        }
        confirmedOnce.delete(change);
        [...outstanding.values()]
          .filter((prompt) => prompt.daemonInstanceId === daemonInstanceId && prompt.hostKeyFingerprint === fingerprint)
          .forEach((prompt) => {
            const matching = create(OperatorPromptSchema, { ...prompt, standing: HostKeyStanding.MATCHES });
            outstanding.set(prompt.promptId, matching);
            publish(create(OperatorPromptUpdateSchema, { update: { case: "issued", value: matching } }));
          });
        return { released: true, rejectionReason: "" };
      },
    },
    raise: (frame) => {
      const prompt = create(OperatorPromptSchema, {
        promptId: frame.promptId,
        daemonInstanceId: frame.daemonInstanceId,
        kind: frame.kind ?? HostPromptKind.SSH_KEY_PASSPHRASE,
        subject: frame.subject,
        expiresAtUnixMs: BigInt(frame.expiresAtUnixMs ?? Date.now() + 60_000),
        sessionId: frame.sessionId ?? "",
        operation: frame.operation ?? HostPromptOperation.UNSPECIFIED,
        hostKeyFingerprint: frame.hostKeyFingerprint ?? "",
        standing: frame.standing ?? HostKeyStanding.UNSPECIFIED,
      });
      outstanding.set(frame.promptId, prompt);
      publish(create(OperatorPromptUpdateSchema, { update: { case: "issued", value: prompt } }));
    },
    resolve,
    answers: () => answers,
    declines: () => declines,
    confirmations: () => confirmations,
    subscriptionCount: () => subscriptions,
  };
}
