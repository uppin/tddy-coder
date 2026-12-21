/**
 * Asks the operator for a prompt's answer on behalf of the daemon that serves this page
 * (`#vault-prompt` 2/5).
 *
 * The store's counterpart to `HostPassphraseDialog`: that dialog encrypts under the raising
 * host's published key — Web Crypto, a pinned key, continuity verdicts — while this one sends
 * the answer in plaintext over the local link, which is what the store takes. There is no key to
 * verify here and nothing to encrypt under, so the two dialogs share only their test ids and
 * their sentence about what the answer is for.
 *
 * A page that is not on the daemon's machine (`local: false`) shows no field: the store would
 * refuse the answer, so the dialog says where to type it instead.
 */

import React, { useState } from "react";
import { HostPromptKind, HostPromptOperation } from "tddy-client-web/gen/host_pb";

export interface OperatorPromptDialogProps {
  hostId: string;
  /** What kind of prompt this answers: a key's, or a credential vault's (`#vault-prompt` 3/5). */
  kind: HostPromptKind;
  /** What the operator calls the raising daemon: the vault title names it. Defaults to `hostId`. */
  daemonLabel?: string;
  /** What is being unlocked. Never a secret. */
  subject: string;
  /**
   * The session the key is needed by, when the prompt belongs to one — so an operator answering
   * from a session's inbox item reads *whose* question this is. Omitted for a host-level prompt.
   */
  sessionLabel?: string;
  /** What the key is needed for (clone, push, …), shown beside the key. Omitted when unknown. */
  operation?: HostPromptOperation;
  /**
   * When the prompt stops being answerable, shown so an operator answering away from the raising
   * screen knows how long they have. Omitted when unknown.
   */
  expiresAtUnixMs?: number;
  /** Whether this page is on the daemon's machine, so an answer typed here will be taken. */
  local: boolean;
  /** Receives the answer as typed — plaintext, over the local link. */
  onSubmit: (secret: string) => void;
  onCancel: () => void;
}

/**
 * The operation a prompt serves, as the dialog's sentence names it — the same words
 * `HostPassphraseDialog` uses, so the two dialogs read as one surface.
 */
function operationText(operation: HostPromptOperation | undefined): string | null {
  switch (operation) {
    case HostPromptOperation.CLONE:
      return "clone";
    case HostPromptOperation.FETCH:
      return "fetch";
    case HostPromptOperation.PUSH:
      return "push";
    case HostPromptOperation.WORKTREE_SYNC:
      return "sync the worktree";
    case HostPromptOperation.ADD_PROJECT:
      return "add the project";
    case HostPromptOperation.AGENT_GIT:
      return "run the agent's git";
    case HostPromptOperation.TARGET_CONNECTION:
      return "reach the target";
    // UNSPECIFIED — and any value a newer daemon adds that this bundle cannot name: the sentence
    // stays about the key and the session, which it can always say.
    default:
      return null;
  }
}

export function OperatorPromptDialog({
  hostId,
  kind,
  daemonLabel,
  subject,
  sessionLabel,
  operation,
  expiresAtUnixMs,
  local,
  onSubmit,
  onCancel,
}: OperatorPromptDialogProps): React.ReactElement {
  const [secret, setSecret] = useState("");
  const [sending, setSending] = useState(false);

  // Empty is refused because an empty answer only wastes the prompt's single use.
  const blocked = sending || secret.length === 0;

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    // Sent once: the prompt takes exactly one answer, and the field must not still hold the
    // secret after it left.
    setSending(true);
    const typed = secret;
    setSecret("");
    try {
      onSubmit(typed);
    } finally {
      setSending(false);
    }
  };

  const handleCancel = () => {
    setSecret("");
    onCancel();
  };

  // Read once: the sentence below uses it twice.
  const operationPhrase = operationText(operation);

  const isVault = kind === HostPromptKind.VAULT_PASSPHRASE;
  const title = isVault
    ? `Unlock the credential vault on ${daemonLabel ?? hostId}`
    : `Passphrase for ${subject}`;
  const sentence = isVault
    ? sessionLabel !== undefined
      ? `${hostId} needs ${subject} for session ${sessionLabel}.`
      : `${hostId} is waiting to unlock ${subject}.`
    : sessionLabel !== undefined
      ? `${hostId} needs ${subject} for session ${sessionLabel}${operationPhrase ? ` to ${operationPhrase}` : ""}.`
      : `${hostId} is waiting to unlock ${subject} and load it into its ssh-agent.`;

  return (
    <div
      data-testid={`host-passphrase-dialog-${hostId}`}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
    >
      <form
        onSubmit={handleSubmit}
        className="bg-background border border-border rounded-md p-4 w-96 flex flex-col gap-3"
      >
        <p className="text-sm font-medium">{title}</p>
        <p className="text-xs text-muted-foreground">
          {sentence}
          {expiresAtUnixMs !== undefined &&
            ` The host stops waiting at ${new Date(expiresAtUnixMs).toLocaleTimeString()}.`}
        </p>
        {!local && (
          <p data-testid="operator-prompt-this-machine-only" className="text-xs text-muted-foreground">
            This prompt can only be answered on the daemon&apos;s own machine: type it in
            Tddy Desktop, or in the dashboard opened at localhost on the daemon&apos;s host.
          </p>
        )}
        {local && (
          <input
            data-testid="host-passphrase-input"
            type="password"
            autoComplete="off"
            value={secret}
            onChange={(e) => setSecret(e.target.value)}
            className="border border-border rounded px-2 py-1 text-sm bg-background"
            placeholder="Passphrase"
          />
        )}
        <div className="flex gap-2 justify-end">
          <button
            type="button"
            data-testid="host-passphrase-cancel"
            onClick={handleCancel}
            className="px-3 py-1 text-xs border border-border rounded hover:bg-muted"
          >
            Cancel
          </button>
          {local && (
            <button
              type="submit"
              data-testid="host-passphrase-submit"
              disabled={blocked}
              className="px-3 py-1 text-xs bg-foreground text-background rounded hover:opacity-90 disabled:opacity-50"
            >
              Send
            </button>
          )}
        </div>
      </form>
    </div>
  );
}
