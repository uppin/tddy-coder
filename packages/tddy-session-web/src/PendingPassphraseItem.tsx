/**
 * A key passphrase a session is waiting on, as an inbox item of that session (`#key-unlock` 2/7).
 *
 * Rendered in two places from the same component: the sessions drawer row (`variant="row"`) and the
 * session view (`variant="banner"`). Both read the session's pending passphrase from
 * `sessionNotificationRegistry` — folded from the `PENDING_PASSPHRASE` session notification, which
 * names the host and the prompt and never the key — and both open `HostPassphraseDialog` bound to
 * **that** prompt id on **that** host (`useHostPromptAnswer(daemonInstanceId, …, promptId)`), so the
 * answer goes back to the host that raised it, a peer daemon's included.
 *
 * The key path, its fingerprint and the key the answer is encrypted under come from the operator's
 * own prompt feed (`StreamHostPrompts`, scoped to the GitHub user), not from the notification. A
 * notification whose prompt that feed does not carry is another operator's key: it reads as theirs
 * and offers no dialog.
 *
 * Renders nothing while the session waits on no passphrase.
 *
 * Test ids: `session-pending-passphrase-<variant>-<sessionId>` (the item) and
 * `session-pending-passphrase-unlock-<variant>-<sessionId>` (its "Unlock key" control, present only
 * for a prompt this operator can answer).
 *
 * PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-inbox-prd.md
 */

import React, { useState, useSyncExternalStore } from "react";
import { PassphraseOperation } from "tddy-client-web/gen/activity_pb";
import { HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { useAuth } from "tddy-client-web";
import { HostPassphraseDialog, useHostPromptAnswer } from "tddy-hosts-web";
import {
  sessionNotificationRegistry,
  type PendingPassphrase,
} from "./lib/sessionNotificationRegistry";

export interface PendingPassphraseItemProps {
  /** The session whose pending passphrase this item offers to answer. */
  sessionId: string;
  /** The session's label, which the dialog names as the one the key is needed by. */
  sessionLabel: string;
  /** `row`: the drawer row's attention item. `banner`: the session view's. */
  variant: "row" | "banner";
}

/**
 * The operation a pending passphrase names, as the dialog's `HostPromptOperation`.
 *
 * The bus carries its own `PassphraseOperation` copy of the enum because importing `host.proto`
 * from `activity.proto` breaks the generated host service module; the two mirror value for value,
 * so the members map one to one and an unnamed operation stays unnamed.
 */
function hostOperationOf(operation: PassphraseOperation): HostPromptOperation | undefined {
  switch (operation) {
    case PassphraseOperation.CLONE:
      return HostPromptOperation.CLONE;
    case PassphraseOperation.FETCH:
      return HostPromptOperation.FETCH;
    case PassphraseOperation.PUSH:
      return HostPromptOperation.PUSH;
    case PassphraseOperation.WORKTREE_SYNC:
      return HostPromptOperation.WORKTREE_SYNC;
    case PassphraseOperation.ADD_PROJECT:
      return HostPromptOperation.ADD_PROJECT;
    case PassphraseOperation.AGENT_GIT:
      return HostPromptOperation.AGENT_GIT;
    case PassphraseOperation.TARGET_CONNECTION:
      return HostPromptOperation.TARGET_CONNECTION;
    default:
      return undefined;
  }
}

export function PendingPassphraseItem({
  sessionId,
  sessionLabel,
  variant,
}: PendingPassphraseItemProps): React.ReactElement | null {
  const pending = useSyncExternalStore(
    (listener) => sessionNotificationRegistry.subscribe(listener),
    () => sessionNotificationRegistry.pendingPassphrase(sessionId),
  );
  if (pending === undefined) return null;
  // Split rather than hooking conditionally: everything below subscribes to the prompt feed, and
  // only a session that is waiting on a passphrase may open one.
  return (
    <PendingPassphraseAttention
      sessionId={sessionId}
      sessionLabel={sessionLabel}
      variant={variant}
      pending={pending}
    />
  );
}

interface PendingPassphraseAttentionProps extends PendingPassphraseItemProps {
  /** The passphrase this session is waiting on, as the notification named it. */
  pending: PendingPassphrase;
}

function PendingPassphraseAttention({
  sessionId,
  sessionLabel,
  variant,
  pending,
}: PendingPassphraseAttentionProps): React.ReactElement {
  const { sessionToken } = useAuth();
  const [dialogOpen, setDialogOpen] = useState(false);
  // The answer we have already sent, from the moment it was sent: the prompt leaves the feed the
  // instant it is answered, but the daemon's resolution notification confirming it takes a round
  // trip to arrive, and until then the item must not read as somebody else's question.
  const [answered, setAnswered] = useState(false);
  /** What the host answered back when it did not take our answer, or `null` while it did (or has
   *  not yet). The resolution notification that follows a refusal clears the item either way. */
  const [answerRefusal, setAnswerRefusal] = useState<string | null>(null);

  // The raising host's own feed, open for as long as the passphrase is pending — the daemon replays
  // whatever is still outstanding to a subscriber arriving late, so the prompt is not missed.
  const { prompt, answering, acceptChangedKey, answer } = useHostPromptAnswer(
    pending.daemonInstanceId,
    true,
    sessionToken ?? "",
    pending.promptId,
  );

  const itemId = `session-pending-passphrase-${variant}-${sessionId}`;
  const unlockId = `session-pending-passphrase-unlock-${variant}-${sessionId}`;

  /** Send the ciphertext the dialog produced. The passphrase itself never leaves this component. */
  const answerPrompt = (encryptedAnswer: Uint8Array) => {
    setAnswered(true);
    setAnswerRefusal(null);
    void answer(encryptedAnswer).then((refusal) => {
      if (refusal !== null) setAnswerRefusal(refusal);
    });
  };

  const unlockControl = (
    <button
      type="button"
      data-testid={unlockId}
      onClick={() => setDialogOpen(true)}
      className="flex-shrink-0 rounded border border-yellow-600/40 px-1.5 py-0.5 text-[10px] leading-none text-yellow-600 hover:bg-yellow-500/10"
    >
      Unlock key
    </button>
  );

  if (prompt !== null) {
    return (
      <>
        {variant === "row" ? (
          <span
            data-testid={itemId}
            title="This session is waiting for a key passphrase"
            className="flex flex-shrink-0 items-center gap-1"
          >
            {unlockControl}
          </span>
        ) : (
          <div
            data-testid={itemId}
            className="flex items-center gap-2 border-b border-border bg-yellow-500/10 px-3 py-1.5 text-xs text-yellow-600"
          >
            <span className="min-w-0 flex-1 truncate">
              This session is waiting for a key passphrase.
            </span>
            {unlockControl}
          </div>
        )}
        {dialogOpen && (
          <HostPassphraseDialog
            hostId={pending.daemonInstanceId}
            subject={prompt.subject}
            // The key in hand, and only what has been established about *it* — the same pair the
            // Hosts screen's add-key row renders from (see `HostAddKeyAction`).
            fingerprint={answering?.check.fingerprint ?? null}
            spkiDer={prompt.hostPublicKey}
            keyContinuity={answering?.check.verdict ?? { kind: "unchecked" }}
            onSubmit={answerPrompt}
            onAcceptChangedKey={acceptChangedKey}
            // Closing the dialog is not giving up on the prompt: the session still waits on it, so
            // the item keeps offering the unlock. `useHostPromptAnswer`'s own `cancel` would
            // disown the prompt for good, which is what a caller whose own call is ending wants
            // (the add-key row, the create-session pane) — not an inbox item standing in for a
            // session that has no say in the matter.
            onCancel={() => setDialogOpen(false)}
            sessionLabel={sessionLabel}
            operation={hostOperationOf(pending.operation)}
            expiresAtUnixMs={pending.expiresAtUnixMs}
          />
        )}
      </>
    );
  }

  if (answered) {
    // The answer is on its way to the host; the resolution notification clears this item. Rendered
    // rather than dropped, so the item does not flicker through somebody else's question on the way
    // out — and a refused answer is said, not swallowed: the dialog is gone by then, so the item is
    // the only place the operator can read why nothing happened.
    const line = answerRefusal ?? "Unlocking — the passphrase was sent.";
    return variant === "row" ? (
      <span
        data-testid={itemId}
        title={line}
        className="flex-shrink-0 max-w-40 truncate text-[10px] leading-none px-1.5 py-0.5 rounded bg-yellow-500/15 text-yellow-600"
      >
        {line}
      </span>
    ) : (
      <div
        data-testid={itemId}
        className="border-b border-border bg-yellow-500/10 px-3 py-1.5 text-xs text-yellow-600"
      >
        {line}
      </div>
    );
  }

  // The prompt is outstanding on its host but this operator's feed does not carry it: the feed is
  // scoped to the GitHub user a prompt was raised for, so this is another operator's key.
  return variant === "row" ? (
    <span
      data-testid={itemId}
      title="Another operator's key is holding this session"
      className="flex-shrink-0 text-[10px] leading-none px-1.5 py-0.5 rounded bg-yellow-500/15 text-yellow-600"
    >
      another operator's key
    </span>
  ) : (
    <div
      data-testid={itemId}
      className="border-b border-border bg-yellow-500/10 px-3 py-1.5 text-xs text-yellow-600"
    >
      Another operator's key is holding this session.
    </div>
  );
}
