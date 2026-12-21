/**
 * The passphrase question a host raises while a session start is cloning, shown over the
 * create-session form.
 *
 * A start that must clone its project blocks on the host's ssh key passphrase, and the form is the
 * only surface the operator is looking at. The question and its answer come through the serving
 * daemon's prompt store (`#vault-prompt` 4/5) — this host's prompts and every peer's alike, in
 * plaintext over the local link; this only decides when to listen — while a start is in flight,
 * against the host that is cloning — and renders nothing the rest of the time, so a form nobody is
 * submitting opens no stream.
 *
 * Feature: docs/ft/daemon/clone-ssh-passphrase.md
 */

import React, { useEffect, useState } from "react";
import type { StartPassphrasePromptProps } from "tddy-session-create-web";
import {
  OperatorPromptDialog,
  useOperatorPromptAnswer,
  useOperatorPrompts,
  usePeerKeyConfirmation,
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
  const { daemons } = useSelectedDaemonSource();
  const daemonLabel = daemons.find((daemon) => daemon.instanceId === instanceId)?.label;

  const storePrompts = useOperatorPrompts(sessionToken, active);
  const storeAnswering = useOperatorPromptAnswer(sessionToken);
  const confirmPeerKey = usePeerKeyConfirmation(storeAnswering);
  // Answered, declined or cancelled here: the prompt leaves the feed when its resolution arrives,
  // but the dialog must not wait for that round trip to close.
  const [handledStorePromptId, setHandledStorePromptId] = useState<string | null>(null);
  useEffect(() => {
    if (!active) setHandledStorePromptId(null);
  }, [active]);
  const storePrompt: OperatorPromptView | null =
    [...storePrompts].reverse().find((shown) => shown.promptId !== handledStorePromptId) ?? null;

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
      standing={storePrompt.key.standing}
      fingerprint={storePrompt.key.fingerprint}
      onConfirmKey={() => void confirmPeerKey(storePrompt)}
      onSubmit={answerStorePrompt}
      onCancel={declineStorePrompt}
    />
  );
}
