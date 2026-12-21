/**
 * A key passphrase a session is waiting on, as an inbox item of that session (`#key-unlock` 2/7).
 *
 * Rendered in two places from the same component: the sessions drawer row (`variant="row"`) and the
 * session view (`variant="banner"`). Both read the session's pending passphrase from
 * `sessionNotificationRegistry` — folded from the `PENDING_PASSPHRASE` session notification, which
 * names the host and the prompt and never the key — and both open a dialog bound to **that**
 * prompt id through the serving daemon's prompt store (`OperatorPromptDialog`, `#vault-prompt`
 * 4/5), answered in plaintext over the local link.
 *
 * The key path comes from the operator's own store feed, not from the notification. A notification
 * whose prompt that feed does not carry is another operator's key: it reads as theirs and offers
 * no dialog.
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
import { PassphraseKind, PassphraseOperation } from "tddy-client-web/gen/activity_pb";
import { HostPromptKind, HostPromptOperation } from "tddy-client-web/gen/host_pb";
import { useAuth, useHostLabel } from "tddy-client-web";
import {
  OperatorPromptDialog,
  useOperatorPromptAnswer,
  useOperatorPrompts,
  usePeerKeyConfirmation,
} from "tddy-hosts-web";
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
    case PassphraseOperation.VAULT_SESSION_START:
      return HostPromptOperation.VAULT_SESSION_START;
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

  // The store's feed carries every outstanding prompt of the operator; the notification names
  // the one this item answers, so the dialog is bound to that id and closes when it resolves.
  // The feed stays open for as long as the passphrase is pending — the daemon replays whatever is
  // still outstanding to a subscriber arriving late, so the prompt is not missed.
  const storePrompts = useOperatorPrompts(sessionToken ?? "", true);
  const storeAnswering = useOperatorPromptAnswer(sessionToken ?? "");
  const confirmPeerKey = usePeerKeyConfirmation(storeAnswering);
  const storePrompt = storePrompts.find((shown) => shown.promptId === pending.promptId) ?? null;

  const itemId = `session-pending-passphrase-${variant}-${sessionId}`;
  const unlockId = `session-pending-passphrase-unlock-${variant}-${sessionId}`;
  const isVault = pending.kind === PassphraseKind.CREDENTIAL_VAULT;
  const hostLabel = useHostLabel()(pending.daemonInstanceId);

  /** Send the passphrase the store dialog produced, in plaintext over the local link. */
  const answerStorePrompt = (secret: string) => {
    if (storePrompt === null) return;
    setAnswered(true);
    setAnswerRefusal(null);
    void storeAnswering.answer(storePrompt, secret).then(
      (result) => {
        if (!result.accepted) {
          setAnswerRefusal(
            result.rejectionReason === ""
              ? "The host refused that answer."
              : `The host refused that answer: ${result.rejectionReason}`,
          );
        }
      },
      (error: unknown) => {
        setAnswerRefusal(
          `The answer could not be sent: ${error instanceof Error ? error.message : String(error)}`,
        );
      },
    );
  };

  const unlockControl = (
    <button
      type="button"
      data-testid={unlockId}
      onClick={() => setDialogOpen(true)}
      className="flex-shrink-0 rounded border border-yellow-600/40 px-1.5 py-0.5 text-[10px] leading-none text-yellow-600 hover:bg-yellow-500/10"
    >
      {isVault ? "Unlock vault" : "Unlock key"}
    </button>
  );

  if (storePrompt !== null) {
    return (
      <>
        {variant === "row" ? (
          <span
            data-testid={itemId}
            title={
              isVault
                ? "This session is waiting for the credential vault passphrase"
                : "This session is waiting for a key passphrase"
            }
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
              {isVault
                ? "This session is waiting for the credential vault passphrase."
                : "This session is waiting for a key passphrase."}
            </span>
            {unlockControl}
          </div>
        )}
        {dialogOpen && (
          <OperatorPromptDialog
            hostId={pending.daemonInstanceId}
            kind={storePrompt.kind}
            daemonLabel={hostLabel}
            subject={storePrompt.subject}
            local={storeAnswering.local}
            standing={storePrompt.key.standing}
            fingerprint={storePrompt.key.fingerprint}
            onConfirmKey={() => void confirmPeerKey(storePrompt)}
            onSubmit={answerStorePrompt}
            // Closing the dialog is not giving up on the prompt: the session still waits on it,
            // so the item keeps offering the unlock.
            onCancel={() => setDialogOpen(false)}
            sessionLabel={sessionLabel}
            operation={
              storePrompt.operation !== HostPromptOperation.UNSPECIFIED
                ? storePrompt.operation
                : hostOperationOf(pending.operation)
            }
            expiresAtUnixMs={storePrompt.expiresAtUnixMs}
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
  // scoped to the GitHub user a prompt was raised for, so this is another operator's question.
  return variant === "row" ? (
    <span
      data-testid={itemId}
      title={
        isVault
          ? "Another operator's vault is holding this session"
          : "Another operator's key is holding this session"
      }
      className="flex-shrink-0 text-[10px] leading-none px-1.5 py-0.5 rounded bg-yellow-500/15 text-yellow-600"
    >
      {isVault ? "another operator's vault" : "another operator's key"}
    </span>
  ) : (
    <div
      data-testid={itemId}
      className="border-b border-border bg-yellow-500/10 px-3 py-1.5 text-xs text-yellow-600"
    >
      {isVault
        ? "Another operator's vault is holding this session."
        : "Another operator's key is holding this session."}
    </div>
  );
}
