/**
 * The passphrase question a host raises while a session start is cloning, shown over the
 * create-session form.
 *
 * A start that must clone its project blocks on the host's ssh key passphrase, and the form is the
 * only surface the operator is looking at. The question and its answer are the Hosts screen's
 * (`useHostPromptAnswer`); this only decides when to listen — while a start is in flight, against
 * the host that is cloning — and renders nothing the rest of the time, so a form nobody is
 * submitting opens no stream.
 *
 * The serving daemon's own prompts arrive through its prompt store instead
 * (`#vault-prompt` 2/5), in plaintext over the local link; any other host keeps the per-host
 * encrypted path until `#vault-prompt` 4/5.
 *
 * Feature: docs/ft/daemon/clone-ssh-passphrase.md
 */

import React, { useEffect, useState } from "react";
import type { StartPassphrasePromptProps } from "tddy-session-create-web";
import {
  HostPassphraseDialog,
  OperatorPromptDialog,
  useHostPromptAnswer,
  useOperatorPromptAnswer,
  useOperatorPrompts,
  type OperatorPromptView,
} from "tddy-hosts-web";
import { useSelectedDaemonSource } from "./rpc/selectedDaemon";

/** The create-session package's prompt slot, filled with the Hosts screen's passphrase dialog. */
export type HostStartPassphrasePromptProps = StartPassphrasePromptProps;

export function HostStartPassphrasePrompt({
  instanceId,
  active,
  sessionToken,
}: HostStartPassphrasePromptProps): React.ReactElement | null {
  // The daemon that served this page answers its own prompts through its prompt store.
  const { daemons, servingInstanceId } = useSelectedDaemonSource();
  const daemonLabel = daemons.find((daemon) => daemon.instanceId === instanceId)?.label;
  const viaStore = servingInstanceId !== undefined && servingInstanceId === instanceId;

  const { prompt, answering, acceptChangedKey, answer, cancel } = useHostPromptAnswer(
    instanceId,
    active && !viaStore,
    sessionToken,
  );
  const storePrompts = useOperatorPrompts(sessionToken, active && viaStore);
  const storeAnswering = useOperatorPromptAnswer(sessionToken);
  // Answered, declined or cancelled here: the prompt leaves the feed when its resolution arrives,
  // but the dialog must not wait for that round trip to close.
  const [handledStorePromptId, setHandledStorePromptId] = useState<string | null>(null);
  useEffect(() => {
    if (!active) setHandledStorePromptId(null);
  }, [active]);
  const storePrompt: OperatorPromptView | null = viaStore
    ? [...storePrompts].reverse().find((shown) => shown.promptId !== handledStorePromptId) ?? null
    : null;

  if (!viaStore) {
    if (prompt === null) return null;
    return (
      <HostPassphraseDialog
        hostId={instanceId}
        subject={prompt.subject}
        // Only what has been established about the key in hand: until its check lands there is nothing
        // to say and nothing to send.
        fingerprint={answering?.check.fingerprint ?? null}
        spkiDer={prompt.hostPublicKey}
        keyContinuity={answering?.check.verdict ?? { kind: "unchecked" }}
        // A refusal has no form field to land in here: the start is still waiting on this very host and
        // reports its own failure when the prompt expires unanswered.
        onSubmit={(encryptedAnswer) => void answer(encryptedAnswer)}
        onAcceptChangedKey={acceptChangedKey}
        onCancel={cancel}
      />
    );
  }

  if (storePrompt === null) return null;

  const answerStorePrompt = (secret: string) => {
    // One prompt accepts exactly one answer, so the question is closed here rather than when the
    // resolution comes back. A refusal has no form field to land in here, as on the per-host path.
    setHandledStorePromptId(storePrompt.promptId);
    void storeAnswering.answer(storePrompt, secret);
  };
  // Cancelling declines the prompt, so the start stops waiting at once instead of waiting out the
  // expiry.
  const declineStorePrompt = () => {
    setHandledStorePromptId(storePrompt.promptId);
    void storeAnswering.decline(storePrompt);
  };

  return (
    <OperatorPromptDialog
      hostId={instanceId}
      kind={storePrompt.kind}
      daemonLabel={daemonLabel}
      subject={storePrompt.subject}
      expiresAtUnixMs={storePrompt.expiresAtUnixMs}
      local={storeAnswering.local}
      onSubmit={answerStorePrompt}
      onCancel={declineStorePrompt}
    />
  );
}
