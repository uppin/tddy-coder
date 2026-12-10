/**
 * Test double for **`HostService.StreamHostPrompts`** and **`AnswerHostPrompt`** — the channel on
 * which a host asks the operator's browser for a key passphrase, and the call that answers it.
 *
 * The real stream stays open for the life of the screen and is silent almost all of the time; it
 * carries a frame only when an operation on that host has blocked on an answer. The fake mirrors
 * that: its generator never completes, and a spec drives it by calling {@link HostPromptFeed.raise}
 * at the moment it wants the question to land.
 *
 * The stream is the **operator's** feed — the daemon scopes it to the GitHub user a prompt was raised
 * for — so a prompt this fake never raises is one this operator cannot see, which is how a spec
 * states "another operator's key".
 *
 * `AnswerHostPrompt` is unary, so the in-memory backend records each request; a spec reads them with
 * `backend.callsTo(HostService.method.answerHostPrompt)`.
 *
 * FIXME: the session-scoped copy of `tddy-hosts-web/cypress/support/rpc/hostPromptFeed.ts` (and of
 * `tddy-web`'s identical one), grown by `session_id` and `operation` (`#key-unlock` 2/7). Cypress
 * support is not exported across packages; see the changeset's Refactoring needed.
 */

import { create } from "@bufbuild/protobuf";
import {
  HostPromptEventSchema,
  HostPromptKind,
  HostPromptOperation,
  type HostPromptEvent,
} from "tddy-client-web/gen/host_pb";

/** One question a host is waiting on, as a spec states it. */
export interface HostPromptFrame {
  readonly promptId: string;
  readonly daemonInstanceId: string;
  /** What is being unlocked — the key path. Never a secret. */
  readonly subject: string;
  /** SPKI DER of the host's RSA public key. */
  readonly hostPublicKey: Uint8Array;
  readonly hostPublicKeyFingerprint: string;
  /** The session the key is needed by; omitted for a host-level prompt. */
  readonly sessionId?: string;
  /** What the key is needed for. Defaults to unspecified. */
  readonly operation?: HostPromptOperation;
  /** Defaults to a minute out, which is what a live daemon stamps. */
  readonly expiresAtUnixMs?: number;
}

export interface HostPromptFeed {
  /** `StreamHostPrompts` and an accepting `AnswerHostPrompt`, spreadable into a `HostService` backend. */
  readonly handlers: Record<string, unknown>;
  /** Deliver one prompt to every subscribed client, now. */
  readonly raise: (frame: HostPromptFrame) => void;
  /** How many clients have opened the stream. */
  readonly subscriptionCount: () => number;
}

export function aHostPromptFeed(): HostPromptFeed {
  const deliverToSubscriber: Array<(event: HostPromptEvent) => void> = [];
  let subscriptions = 0;

  return {
    handlers: {
      async *streamHostPrompts(): AsyncGenerator<HostPromptEvent> {
        subscriptions += 1;
        const queued: HostPromptEvent[] = [];
        let wake: () => void = () => undefined;
        deliverToSubscriber.push((event) => {
          queued.push(event);
          wake();
        });
        // Never returns: the real feed lives as long as the screen does.
        for (;;) {
          while (queued.length > 0) {
            yield queued.shift() as HostPromptEvent;
          }
          await new Promise<void>((resolve) => {
            wake = resolve;
          });
        }
      },
      // The host takes the answer. What was sent is what the spec reads back off the backend.
      answerHostPrompt: async () => ({ accepted: true, rejectionReason: "" }),
    },

    raise: (frame: HostPromptFrame) => {
      // A prompt raised with nobody listening reaches nobody — exactly as on the wire — so the helper
      // says so instead of letting a mis-sequenced spec fail three lines later.
      if (deliverToSubscriber.length === 0) {
        throw new Error(
          "raised a host prompt before the screen subscribed — wait for the stream to open first",
        );
      }
      const event = create(HostPromptEventSchema, {
        promptId: frame.promptId,
        daemonInstanceId: frame.daemonInstanceId,
        kind: HostPromptKind.SSH_KEY_PASSPHRASE,
        subject: frame.subject,
        hostPublicKey: frame.hostPublicKey,
        hostPublicKeyFingerprint: frame.hostPublicKeyFingerprint,
        expiresAtUnixMs: BigInt(frame.expiresAtUnixMs ?? Date.now() + 60_000),
        sessionId: frame.sessionId ?? "",
        operation: frame.operation ?? HostPromptOperation.UNSPECIFIED,
      });
      deliverToSubscriber.forEach((deliver) => deliver(event));
    },

    subscriptionCount: () => subscriptions,
  };
}
