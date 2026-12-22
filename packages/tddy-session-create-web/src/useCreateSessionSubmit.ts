import { useState } from "react";
import type { Client } from "@connectrpc/connect";
import { rpcFailureText } from "tddy-client-web";
import { flushSync } from "react-dom";
import type { SessionService } from "tddy-client-web/gen/session_pb";
import type { SessionAttachments } from "./hooks/useSessionAttachments";
import type { CreateSessionPaneProps } from "./createSessionPaneProps";
import { buildStartSessionRequest, type CreateSessionFormValues } from "./createSessionRequest";
import { useHandOffStart } from "./handedOffStarts";
import { TDDY_CODER_LAUNCH } from "./cliHarnessOptions";

export interface UseCreateSessionSubmitArgs {
  /** The form's current values, as `buildStartSessionRequest` reads them. */
  form: CreateSessionFormValues;
  /** Why an attach row would be refused, or `null` when every row is acceptable. */
  attachmentProblem: SessionAttachments["problem"];
  resetAttachmentProgress: SessionAttachments["resetProgress"];
  stageAttachments: SessionAttachments["stageAttachments"];
  /** The session service on the host the start runs on — its streamed start is handed off. */
  client: Client<typeof SessionService>;
  onCreated: CreateSessionPaneProps["onCreated"];
  /** Called once the start has its task and the stream is handed off (`#start-tab` 8/8). */
  onHandedOff: CreateSessionPaneProps["onHandedOff"];
  /** The chosen agent's label — what the handed-off start's row calls it. */
  agentLabel: string;
  sessionToken: string;
}

/**
 * Creating the session: whether Create is enabled, the submitting/error state, and the streamed
 * start handed off on `started` (`#start-tab` 8/8). The pane shows no step list or Cancel of its
 * own and raises no branch-conflict or missing-tmux prompt after `started`: the hand-off store
 * records those endings and the start's Progress tab offers the choices. A refusal before the
 * start has a task rejects the hand-off and lands in `error`, keeping the form.
 */
export function useCreateSessionSubmit({
  form,
  attachmentProblem,
  resetAttachmentProgress,
  stageAttachments,
  client,
  onCreated,
  onHandedOff,
  agentLabel,
}: UseCreateSessionSubmitArgs) {
  const handOff = useHandOffStart();
  const [submitting, setSubmitting] = useState(false);
  const [handedOff, setHandedOff] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const { projectId, selectedAgentId, toolPath, model } = form;
  const isSubmitEnabled = (() => {
    if (submitting) return false;
    // A handed-off start has left this form for its Progress tab; it cannot be started twice here.
    if (handedOff) return false;
    // An attachment the daemon would refuse (duplicate or unsafe basename) fails the whole creation,
    // so it is refused in the form instead.
    if (attachmentProblem !== null) return false;
    // A model is required and comes from the daemon-advertised catalog; a failed/loading probe
    // leaves `model` empty, which disables Create (no fallback). An agent whose launch binds
    // no model takes none, so its Create needs only the project.
    if (form.sessionLaunch === TDDY_CODER_LAUNCH) {
      return Boolean(projectId && selectedAgentId && toolPath && model);
    }
    if (form.cliFeatures !== undefined && !form.cliFeatures.bindsModel) {
      return Boolean(projectId);
    }
    return Boolean(projectId && model);
  })();

  const handleSubmit = async () => {
    // Use flushSync to commit the submitting state synchronously before the async fetch starts.
    // This ensures the Create button is visibly disabled in the very next render cycle, even
    // if the network response arrives quickly (e.g. in tests with a fast stub).
    flushSync(() => {
      setSubmitting(true);
      setHandedOff(false);
      setError(null);
      resetAttachmentProgress();
    });
    try {
      // Uploads only what is not already on the staging host.
      const requestAttachments = await stageAttachments();
      const sent = buildStartSessionRequest(form, null, requestAttachments);
      // Always streamed, and handed off the moment the host names the start's task: the store
      // keeps reading it after this pane has left for the start's Progress tab.
      await handOff({
        startStream: (streamed) => client.streamStartSession(streamed),
        request: sent,
        label: agentLabel || sent.sessionType || "",
        projectId: form.projectId,
        onStarted: onHandedOff,
        onSucceeded: onCreated,
      });
      // The start has left for its Progress tab: this form offers no Cancel for it any more.
      setHandedOff(true);
    } catch (err) {
      // The daemon's reason, without the RPC code prefix, so a multi-line refusal — the key
      // check names the target, the key and the fixes — reads as it was written.
      setError(rpcFailureText(err));
    } finally {
      setSubmitting(false);
    }
  };

  return {
    submitting,
    handedOff,
    error,
    isSubmitEnabled,
    handleSubmit: () => void handleSubmit(),
  };
}
