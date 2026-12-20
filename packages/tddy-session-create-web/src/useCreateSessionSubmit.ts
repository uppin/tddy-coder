import { useRef, useState } from "react";
import { Code, ConnectError } from "@connectrpc/connect";
import { rpcFailureText } from "tddy-client-web";
import { flushSync } from "react-dom";
import type { BranchConflict, StartTaskStarted } from "tddy-client-web/gen/session_pb";
import {
  startSessionOverridesFor,
  type BranchConflictResolution,
  type BranchFieldOverrides,
} from "./lib/branchConflict";
import type {
  SessionAttachmentInit,
  StartSessionRequestInit,
  useSessionAttachments,
} from "./hooks/useSessionAttachments";
import type { CreateSessionPaneProps } from "./createSessionPaneProps";
import { buildStartSessionRequest, type CreateSessionFormValues } from "./createSessionRequest";
import { isMissingTmuxRefusal } from "./lib/startRefusals";
import { TDDY_CODER_LAUNCH } from "./cliHarnessOptions";

type SessionAttachments = ReturnType<typeof useSessionAttachments>;

/**
 * The missing-tmux prompt a refused start opens (`#target-tmux-default` 2/2): the target has no
 * tmux and the start did not explicitly opt out. The retry re-runs the refused attempt's own
 * creation — a branch-conflict resolution's fields included — explicitly without tmux.
 */
interface MissingTmuxPrompt {
  /** The target the refused start named, as the operator knows it. */
  targetLabel: string;
  /** The branch fields the refused attempt carried. */
  branchOverrides: BranchFieldOverrides | null;
}

export interface UseCreateSessionSubmitArgs {
  /** The form's current values, as `buildStartSessionRequest` reads them. */
  form: CreateSessionFormValues;
  /**
   * The start's target, as the operator knows it — what the missing-tmux prompt names
   * (`#target-tmux-default` 2/2). Empty when the start names no target.
   */
  targetLabel: string;
  /** Why an attach row would be refused, or `null` when every row is acceptable. */
  attachmentProblem: SessionAttachments["problem"];
  resetAttachmentProgress: SessionAttachments["resetProgress"];
  stageAttachments: SessionAttachments["stageAttachments"];
  startSessionStreamed: SessionAttachments["startSessionStreamed"];
  onCreated: CreateSessionPaneProps["onCreated"];
  /**
   * Called once the start has its task and the stream is handed off through `useHandOffStart`
   * (`#start-tab` 8/8); `onCreated` then runs as the hand-off's `onSucceeded`.
   *
   * TODO(pane-handoff): implement — hand off on `started` and drop the in-form step list, Cancel and
   * the branch-conflict / missing-tmux prompts raised after `started`.
   */
  onHandedOff?: CreateSessionPaneProps["onHandedOff"];
  /** Cancels the task a start runs as. Absent: a start in progress cannot be cancelled. */
  taskClient?: CreateSessionPaneProps["taskClient"];
  sessionToken: string;
}

/** The missing-tmux refusal is shared with the hand-off store: see `lib/startRefusals.ts`. */

/**
 * Creating the session: whether Create is enabled, the submitting/error state, the streamed start, and the branch-conflict
 * prompt a refused start opens. Lifted out of `CreateSessionPane.tsx` unchanged — the handlers are
 * rebuilt on every render over that render's form values, exactly as they were inline.
 */
export function useCreateSessionSubmit({
  form,
  targetLabel,
  attachmentProblem,
  resetAttachmentProgress,
  stageAttachments,
  startSessionStreamed,
  onCreated,
  taskClient,
  sessionToken,
}: UseCreateSessionSubmitArgs) {
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Set when the daemon refused a creation because another session already owns the requested branch.
  // The form stays mounted behind the prompt, so cancelling returns to it with its values intact.
  const [branchConflict, setBranchConflict] = useState<BranchConflict | null>(null);
  // Set when the daemon refused a target start because the target has no tmux and the start did
  // not explicitly opt out (`#target-tmux-default` 2/2). The form stays mounted behind the prompt,
  // so cancelling returns to it with its values intact.
  const [missingTmux, setMissingTmux] = useState<MissingTmuxPrompt | null>(null);
  // The task the running start named (what Cancel addresses), whether Cancel was pressed, and
  // whether the host ended the start because of it.
  const startTask = useRef<StartTaskStarted | null>(null);
  const [startTaskKnown, setStartTaskKnown] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [startCancelled, setStartCancelled] = useState(false);

  const { projectId, selectedAgentId, toolPath, model } = form;
  const isSubmitEnabled = (() => {
    if (submitting) return false;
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

  /** Build one `StartSession` request for the current form state. */
  const startSessionRequest = (
    branchOverrides: BranchFieldOverrides | null,
    requestAttachments: SessionAttachmentInit[],
  ): StartSessionRequestInit => buildStartSessionRequest(form, branchOverrides, requestAttachments);

  const submitCreation = async (
    branchOverrides: BranchFieldOverrides | null,
    // The missing-tmux prompt's **Start without tmux**: the identical start again, explicitly
    // without tmux. Absent for an ordinary submit, which sends the form's own choice.
    tmuxOverride: boolean | undefined = undefined,
  ) => {
    // Use flushSync to commit the submitting state synchronously before the async fetch starts.
    // This ensures the Create button is visibly disabled in the very next render cycle, even
    // if the network response arrives quickly (e.g. in tests with a fast stub).
    flushSync(() => {
      setSubmitting(true);
      setError(null);
      // A new attempt supersedes a prompt left open: its own outcome answers for itself.
      setMissingTmux(null);
      setStartCancelled(false);
      setCancelling(false);
      setStartTaskKnown(false);
      startTask.current = null;
      resetAttachmentProgress();
    });
    // What this attempt sends, once the request is built: the guard that keys the missing-tmux
    // prompt reads the explicit off off of it. `undefined` while it is not built yet — a staging
    // failure fails the attempt before any request exists.
    let sent: StartSessionRequestInit | undefined;
    try {
      // Uploads only what is not already on the staging host, so answering a branch-conflict prompt
      // re-runs the creation without re-sending bytes that already arrived.
      const requestAttachments: SessionAttachmentInit[] = await stageAttachments();
      const request = startSessionRequest(branchOverrides, requestAttachments);
      sent = tmuxOverride === undefined ? request : { ...request, runInTmux: tmuxOverride };
      // Always streamed: the host reports the step it is in (worktree, agent) as well as the
      // per-attachment progress, and ends the stream with the one result that creates the session.
      const res = await startSessionStreamed(sent, (task) => {
        startTask.current = task;
        setStartTaskKnown(true);
      });
      if (res === null) {
        // The form unmounted while the host was still working; it owns no navigation any more.
        return;
      }
      if (res.branchConflict) {
        // Another session owns the branch and nothing was created — ask the operator how to proceed
        // instead of navigating to a session that does not exist.
        setBranchConflict(res.branchConflict);
        return;
      }
      onCreated(res.sessionId);
    } catch (err) {
      // A start the operator cancelled ends CANCELLED: that is their own doing, not a failure.
      if (err instanceof ConnectError && err.code === Code.Canceled) {
        setStartCancelled(true);
      } else if (sent !== undefined && isMissingTmuxRefusal(err) && sent.runInTmux !== false) {
        // The target has no tmux and this start did not opt out: offer the choice instead of the
        // raw refusal — start without tmux, or cancel and install tmux on the target first.
        setMissingTmux({ targetLabel, branchOverrides });
      } else {
        // The daemon's reason, without the RPC code prefix, so a multi-line refusal — the key
        // check names the target, the key and the fixes — reads as it was written.
        setError(rpcFailureText(err));
      }
    } finally {
      setSubmitting(false);
      setCancelling(false);
    }
  };

  /**
   * Cancel the start in progress: ask the host doing the work to cancel its task. The stream then
   * ends CANCELLED, which `submitCreation` turns into the cancelled notice — nothing is closed here.
   */
  const cancelStart = async () => {
    const task = startTask.current;
    if (!taskClient || !task) return;
    setCancelling(true);
    try {
      await taskClient.cancelTask({
        sessionToken,
        taskId: task.taskId,
        daemonInstanceId: task.daemonInstanceId,
      });
    } catch (err) {
      setCancelling(false);
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  // Offered only when there is a service to cancel through; enabled once the start has named its task.
  const startCancel = taskClient
    ? { enabled: startTaskKnown && !cancelling, cancelling, cancelled: startCancelled, cancel: cancelStart }
    : undefined;

  const handleSubmit = () => submitCreation(null);

  /**
   * Apply the operator's answer to the branch-conflict prompt. "Switch" submits nothing: it hands the
   * owning session's id to `onCreated`, which is what selects and attaches a session. The other two
   * choices re-run creation with the branch fields that choice implies.
   */
  const resolveBranchConflict = (
    conflict: BranchConflict,
    resolution: BranchConflictResolution,
  ) => {
    const branchOverrides = startSessionOverridesFor(resolution, conflict);
    setBranchConflict(null);
    if (branchOverrides === null) {
      // `owner` is only optional because proto3 message fields always are in the generated types —
      // a reported conflict always names the session that holds the branch.
      onCreated(conflict.owner?.sessionId ?? "");
      return;
    }
    void submitCreation(branchOverrides);
  };

  /**
   * The missing-tmux prompt's **Start without tmux** (`#target-tmux-default` 2/2): the refused
   * attempt's creation again, explicitly without tmux — once. The prompt is gone while it runs,
   * and a failure of the retry itself is shown as any other refusal, never re-prompted.
   */
  const startWithoutTmux = () => {
    const refused = missingTmux;
    setMissingTmux(null);
    if (refused !== null) void submitCreation(refused.branchOverrides, false);
  };

  /** The missing-tmux prompt's **Cancel**: start nothing; the form stays as filled. */
  const cancelMissingTmux = () => setMissingTmux(null);

  return {
    submitting,
    error,
    branchConflict,
    setBranchConflict,
    missingTmux,
    startWithoutTmux,
    cancelMissingTmux,
    isSubmitEnabled,
    handleSubmit,
    resolveBranchConflict,
    startCancel,
  };
}
