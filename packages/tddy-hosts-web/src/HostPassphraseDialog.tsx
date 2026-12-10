/**
 * Asks the operator for an SSH key's passphrase, on behalf of a host that is waiting on it
 * (`#hosts-screen 6/8`).
 *
 * The `KEY_PASSPHRASE` question on `StreamHostPrompts`. A desktop's credentials are the other
 * question on that feed, and are answered by `HostDesktopSignInDialog` (`#host-desktops 8/8`), which
 * keeps this dialog's guarantees: the fingerprint is shown, a changed key blocks the answer, and the
 * plaintext never leaves the component.
 *
 * Server-initiated: the host raised the question on `StreamHostPrompts` and is blocked until an
 * answer comes back. It is the last place in this app that asks a person for a secret before a
 * call — the session screen-sharing form no longer does, because a session's own key opens the
 * credential store the desktop password lives in.
 *
 * The dialog always names the host and shows its public-key fingerprint — the one derived from the
 * key that will do the encrypting, which is what its caller passes — so an operator can verify out
 * of band before handing over a secret. A **changed** key blocks submission entirely rather than
 * warning and proceeding, and is released only by an operator who says, in two deliberate steps,
 * that they checked the new key with the host itself.
 *
 * The encryption happens *here*, not in the caller: the plaintext then exists only inside this
 * component's state, and every path out of the dialog carries ciphertext. A caller handed the
 * passphrase would be one `console.log` away from undoing the whole node.
 */

import React, { useState } from "react";
import { encryptForHost } from "./encryptForHost";
import type { KeyPinVerdict } from "./hostKeyPinning";
import { HostKeyContinuityNotices, keyContinuityBlocks } from "./HostKeyContinuityNotices";
import { HostPromptOperation } from "tddy-client-web/gen/host_pb";

export interface HostPassphraseDialogProps {
  hostId: string;
  /** What is being unlocked — e.g. the key file name. Never a secret. */
  subject: string;
  /**
   * The host's public-key fingerprint, shown for out-of-band verification.
   *
   * Derived by the caller from {@link HostPassphraseDialogProps.spkiDer}, never the string a prompt
   * advertised beside it: an operator comparing this against the host is comparing the key their
   * passphrase is encrypted under. `null` where none could be derived, which is a state that blocks
   * anyway — see `underivable` on the verdict.
   */
  fingerprint: string | null;
  /** The host's published SPKI DER public key, which the answer is encrypted under. */
  spkiDer: Uint8Array;
  /**
   * What the continuity check concluded about this host's key — the one thing the dialog is told
   * about the pin, and both what it blocks on and what it says.
   *
   * A separate `keyChanged` boolean stood beside this verdict while the verdict had no reader. Two
   * props encoding the same fact can disagree, and the arm that would have gone unsaid is exactly
   * the one worth saying: `unverified` means no conclusion was available at all — no key was
   * presented, or storage refused to be read — so the sighting is evidence of nothing, in either
   * direction. Rendering it as an ordinary first sighting would let an active substitution look
   * routine, which is precisely what the pin exists to prevent.
   *
   * `changed`, `mismatched`, `underivable` and `unchecked` block the answer. `unverified` warns and
   * does **not**: a host that cannot be pin-checked has not been caught doing anything, and refusing
   * here would make the feature unusable in any browser that will not store a pin.
   */
  keyContinuity: KeyPinVerdict;
  /** Receives the RSA-OAEP ciphertext — the answer itself never leaves this component. */
  onSubmit: (encryptedAnswer: Uint8Array) => void;
  /**
   * The operator has verified the changed key with the host and accepts it as the new pin.
   *
   * Offered for `changed` alone. A rotated host key would otherwise lock the operator out of their
   * own host permanently — the daemon regenerating `host-prompt-key.pem` is enough to cause it —
   * with no remedy short of clearing browser storage. `mismatched` gets no such path: a frame whose
   * two halves contradict each other is not a key anybody can choose to trust.
   */
  onAcceptChangedKey: () => void;
  onCancel: () => void;
  /**
   * The session the key is needed by, when the prompt belongs to one (`#key-unlock` 2/7) — so an
   * operator answering from a session's inbox item reads *whose* question this is. Omitted for a
   * host-level prompt (the Hosts screen's add-key).
   */
  sessionLabel?: string;
  /** What the key is needed for (clone, push, …), shown beside the key. Omitted when unknown. */
  operation?: HostPromptOperation;
  /**
   * When the prompt stops being answerable, shown so an operator answering away from the raising
   * screen knows how long they have (`#key-unlock` 2/7). Omitted when unknown.
   */
  expiresAtUnixMs?: number;
}

/**
 * The operation a prompt serves, as the dialog's sentence names it — lowercase, so it reads inside
 * "needs <key> for session <label> to <op>". `null` for an operation the prompt did not name, which
 * the sentence then leaves out rather than guessing at.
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

export function HostPassphraseDialog({
  hostId,
  subject,
  fingerprint,
  spkiDer,
  keyContinuity,
  onSubmit,
  onAcceptChangedKey,
  onCancel,
  sessionLabel,
  operation,
  expiresAtUnixMs,
}: HostPassphraseDialogProps): React.ReactElement {
  const [passphrase, setPassphrase] = useState("");
  const [encrypting, setEncrypting] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  // Empty is refused because an empty answer only wastes the host's single-use prompt: an empty
  // passphrase unlocks no encrypted key. `encrypting` is refused because one prompt accepts exactly
  // one answer. Each blocking key state is refused for a reason of its own, spelled out beside its
  // notice below.
  const keyBlocks = keyContinuityBlocks(keyContinuity);
  const answerMissing = passphrase.length === 0;
  const blocked = keyBlocks || encrypting || answerMissing;

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    setEncrypting(true);
    setFailure(null);
    try {
      const encryptedAnswer = await encryptForHost(spkiDer, passphrase);
      setPassphrase("");
      onSubmit(encryptedAnswer);
    } catch (error) {
      // The answer never left, so say so rather than leaving the operator watching a dead dialog.
      // The field is still cleared: a secret on screen after a failure is the same secret on screen.
      setPassphrase("");
      setFailure(error instanceof Error ? error.message : String(error));
    } finally {
      setEncrypting(false);
    }
  };

  const handleCancel = () => {
    setPassphrase("");
    onCancel();
  };

  // Read once: the sentence below uses it twice, and the call maps the enum on every read.
  const operationPhrase = operationText(operation);

  return (
    <div
      data-testid={`host-passphrase-dialog-${hostId}`}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
    >
      <form
        onSubmit={handleSubmit}
        className="bg-background border border-border rounded-md p-4 w-96 flex flex-col gap-3"
      >
        <p className="text-sm font-medium">Passphrase for {subject}</p>
        <p className="text-xs text-muted-foreground">
          {sessionLabel !== undefined
            ? `${hostId} needs ${subject} for session ${sessionLabel}${operationPhrase ? ` to ${operationPhrase}` : ""}.`
            : `${hostId} is waiting to unlock ${subject} and load it into its ssh-agent.`}
          {expiresAtUnixMs !== undefined &&
            ` The host stops waiting at ${new Date(expiresAtUnixMs).toLocaleTimeString()}.`}
        </p>
        <HostKeyContinuityNotices
          hostId={hostId}
          fingerprint={fingerprint}
          keyContinuity={keyContinuity}
          onAcceptChangedKey={onAcceptChangedKey}
        />
        {failure !== null && (
          <p data-testid="host-passphrase-failure" className="text-xs text-destructive">
            Nothing was sent: {failure}
          </p>
        )}
        <input
          data-testid="host-passphrase-input"
          type="password"
          autoComplete="off"
          value={passphrase}
          disabled={keyBlocks}
          onChange={(e) => setPassphrase(e.target.value)}
          className="border border-border rounded px-2 py-1 text-sm bg-background"
          placeholder="Passphrase"
        />
        <div className="flex gap-2 justify-end">
          <button
            type="button"
            data-testid="host-passphrase-cancel"
            onClick={handleCancel}
            className="px-3 py-1 text-xs border border-border rounded hover:bg-muted"
          >
            Cancel
          </button>
          <button
            type="submit"
            data-testid="host-passphrase-submit"
            disabled={blocked}
            className="px-3 py-1 text-xs bg-foreground text-background rounded hover:opacity-90 disabled:opacity-50"
          >
            Send
          </button>
        </div>
      </form>
    </div>
  );
}
