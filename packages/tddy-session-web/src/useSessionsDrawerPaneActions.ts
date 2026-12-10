import { useCallback, useEffect, useState, type MutableRefObject } from "react";
import type { Client } from "@connectrpc/connect";
import { ResumeMode, Signal, type SessionEntry, type SessionService } from "tddy-client-web/gen/session_pb";
import type { HostConnection } from "tddy-client-web/connections/types";
import { useActionFailure } from "tddy-client-web";
import { requestSessionsRefresh } from "./lib/sessionsRefreshBridge";
import { actionFailed, hostNotConnected } from "tddy-client-web";
import { owningHostForSession } from "./utils/crossHostSessions";
import type { AttachClaim } from "./attachClaim";
import type { UseSessionAttachmentResult } from "./useSessionAttachment";
import type { ResumeProgressListener } from "./resumeProgress";
import { useHostLabel } from "tddy-client-web";
import { useResumeRetryCycle, type ResumeRetryCycle } from "./resumeRetryCycle";

export interface SessionsDrawerPaneActionsOptions {
  selectedSession: SessionEntry | null;
  selectedSessionId: string | null;
  selectedInstanceId: string | null;
  /** The selected session's attachment — its state, and the actions that change it. */
  attachment: Pick<
    UseSessionAttachmentResult,
    "state" | "resumeSession" | "deleteSession" | "signalSession"
  >;
  /** The connection to the selected session's owning host; `null` when no wire reaches it. */
  activeHost: HostConnection | null;
  /** The owning host's `SessionService` client; `null` when no wire reaches it. */
  activeClient: Client<typeof SessionService> | null;
  sessionToken: string;
  attachClaimRef: MutableRefObject<AttachClaim | null>;
  /** The list snapshot the operator is acting on — stamped on the claim a resume takes. */
  listGeneration: number;
  /** Called once a resume has landed, so the session reads as live before the next listing. */
  onResumed: (sessionId: string) => void;
}

export interface SessionsDrawerPaneActions {
  /** Why the selected session's last pane action failed, ready to render; `null` while none has. */
  readonly paneError: string | null;
  /**
   * The resume in flight — the session being resumed and the host whose passphrase question to
   * listen for — or `null` when nothing is resuming (`#target-key` 3/3). A session on a target
   * whose key the target's agent lost blocks on that question while its resume waits.
   */
  readonly resuming: { sessionId: string; hostInstanceId: string } | null;
  /** Record an attach that failed — or could not be attempted — as the pane's failure. */
  readonly reportAttachFailure: (error: unknown) => void;
  /** Resume `sessionId` and say nothing of a failure: the pane's error shows it. */
  readonly handleResume: (sessionId: string) => void;
  /** Resume `sessionId`. Resolves once it is attached; rejects with why it did not land. */
  readonly resume: (sessionId: string, onProgress?: ResumeProgressListener) => Promise<void>;
  /**
   * The reactivation's resume (`#live-truth` 5/5): the same claim, passphrase listening and
   * streamed attach as {@link resume}, in the caller's mode — a re-attach-only never relaunches
   * the agent — and cancelled by `signal`. Rejects with the daemon's own words.
   */
  readonly reactivate: (
    sessionId: string,
    mode: ResumeMode,
    onProgress?: ResumeProgressListener,
    signal?: AbortSignal,
  ) => Promise<void>;
  /** The resume retry cycle: a failed resume re-fires on the claim's back-off
   *  until it lands, the selection changes, or the operator cancels it — saying the current
   *  error and when the next attempt is due while it waits. */
  readonly resumeRetry: ResumeRetryCycle;
  readonly handleDelete: (sessionId: string) => void;
  readonly handleTerminate: (sessionId: string) => void;
  /**
   * The session whose Terminate is in flight — a stop answers only once the agent is gone, up
   * to the daemon's SIGTERM grace — or `null` when no stop is running (`#hard-stop` 1/5).
   */
  readonly terminatingSessionId: string | null;
}

/**
 * The selected session's pane actions — Resume, Delete, Terminate — and the one place their
 * failures land.
 *
 * Why the selected session's last pane action failed: an attach, Resume, Delete or Terminate that
 * could not reach the session's owning host, said with the host named. A failure the daemon itself
 * reported lands on the attachment's `error` state instead; both are returned as one `paneError`.
 */
export function useSessionsDrawerPaneActions({
  selectedSession,
  selectedSessionId,
  selectedInstanceId,
  attachment,
  activeHost,
  activeClient,
  sessionToken,
  attachClaimRef,
  listGeneration,
  onResumed,
}: SessionsDrawerPaneActionsOptions): SessionsDrawerPaneActions {
  const { state, resumeSession, deleteSession, signalSession } = attachment;
  const hostLabel = useHostLabel();
  const paneFailure = useActionFailure();
  const { report: reportPaneFailure, clear: clearPaneFailure } = paneFailure;
  const [resuming, setResuming] = useState<{ sessionId: string; hostInstanceId: string } | null>(
    null,
  );
  const [terminatingSessionId, setTerminatingSessionId] = useState<string | null>(null);

  const owningHostLabel = useCallback(
    () =>
      hostLabel(
        selectedSession ? owningHostForSession(selectedSession, selectedInstanceId ?? "") : (selectedInstanceId ?? ""),
      ),
    [hostLabel, selectedSession, selectedInstanceId],
  );
  const reportAttachFailure = useCallback(
    (err: unknown) => reportPaneFailure(actionFailed("Attach", err)),
    [reportPaneFailure],
  );
  // A pane failure is about the session it happened on, and is settled by that session attaching.
  useEffect(() => clearPaneFailure(), [selectedSessionId, clearPaneFailure]);
  useEffect(() => {
    if (state.status === "connected") clearPaneFailure();
  }, [state.status, clearPaneFailure]);

  // The one Resume action: the top bar's and the Agent tab's toast both call it. Resolves once the
  // session is attached; rejects with why the resume did not land, which the toast shows. An
  // Agent tab's toast reports each streamed event to its `onProgress` (`#live-truth` 2/5). The
  // reactivation's resume is the same action in the caller's mode (`#live-truth` 5/5).
  const runResume = useCallback(
    async (
      sessionId: string,
      onProgress: ResumeProgressListener | undefined,
      opts?: { mode?: ResumeMode; signal?: AbortSignal },
    ): Promise<string | null> => {
      clearPaneFailure();
      if (!activeHost) {
        const failure = actionFailed("Resume", hostNotConnected(owningHostLabel()));
        reportPaneFailure(failure);
        throw failure;
      }
      // `ResumeSession` returns the session's routing and `useSessionAttachment` puts the screen
      // straight into `connected` — the attach for this live epoch is already done.
      // Claiming it here stops the liveness effect from firing a second `ConnectSession` when the next
      // list poll reports the session alive, which would mint a fresh browser identity and bounce the
      // terminal through a reconnect and another `ClaimTerminalControl`. The claim is stamped with the
      // snapshot the operator acted on, so the dormant readings still in flight cannot revoke it.
      attachClaimRef.current = { sessionId, listGeneration };
      // While the resume waits, the pane listens for the session's host's passphrase question
      // (`#target-key` 3/3): a target session whose key the target's agent lost blocks on it, and
      // this pane is the surface the operator is looking at. Listened for on the session's own host.
      setResuming({
        sessionId,
        hostInstanceId: selectedSession
          ? owningHostForSession(selectedSession, selectedInstanceId ?? "")
          : (selectedInstanceId ?? ""),
      });
      try {
        const failure = await resumeSession(sessionId, sessionToken, activeHost, onProgress, opts);
        if (failure !== null) {
          // The resume never landed, so no attach was taken after all — release the claim so the
          // liveness effect can still attach if the session turns out to be alive. Only while it
          // is still this resume's claim: a selection that moved on has taken it for its own attach.
          if (attachClaimRef.current?.sessionId === sessionId) {
            attachClaimRef.current = null;
          }
          return failure;
        }
        onResumed(sessionId);
        return null;
      } finally {
        setResuming((current) => (current?.sessionId === sessionId ? null : current));
      }
    },
    [
      activeHost,
      clearPaneFailure,
      owningHostLabel,
      reportPaneFailure,
      attachClaimRef,
      listGeneration,
      selectedSession,
      selectedInstanceId,
      resumeSession,
      sessionToken,
      onResumed,
    ],
  );

  const resume = useCallback(
    async (sessionId: string, onProgress?: ResumeProgressListener): Promise<void> => {
      const failure = await runResume(sessionId, onProgress);
      if (failure !== null) {
        throw new Error(`Resume failed: ${failure}`);
      }
    },
    [runResume],
  );

  const reactivate = useCallback(
    async (
      sessionId: string,
      mode: ResumeMode,
      onProgress?: ResumeProgressListener,
      signal?: AbortSignal,
    ): Promise<void> => {
      const failure = await runResume(sessionId, onProgress, { mode, signal });
      if (failure !== null) {
        // The daemon's own words, as the reactivation's toast shows them.
        throw new Error(failure);
      }
    },
    [runResume],
  );

  // The failed resume's retry cycle, one per selected session — `handleResume`
  // starts it, the selection changing cancels it.
  const resumeRetry = useResumeRetryCycle(resume, selectedSessionId);

  // The top bar's and the inspector's Resume. A failed resume is not a dead end: the retry cycle
  // re-fires the attempt on the shared back-off until it lands, the selection changes, or the
  // operator cancels it — saying the current error and when the next attempt is due while it
  // waits (the drawer renders `ResumeRetryNotice` from `resumeRetry`). `resume`'s own rejection
  // is the cycle's failure, not the pane's: nothing further to swallow here.
  const handleResume = (sessionId: string) => {
    resumeRetry.start(sessionId);
  };

  const handleDelete = (sessionId: string) => {
    clearPaneFailure();
    if (!activeClient) {
      reportPaneFailure(actionFailed("Delete", hostNotConnected(owningHostLabel())));
      return;
    }
    // Never rejects — a refused delete is the attachment's `error` state.
    void deleteSession(sessionId, sessionToken, activeClient);
  };

  const handleTerminate = (sessionId: string) => {
    clearPaneFailure();
    if (!activeClient) {
      reportPaneFailure(actionFailed("Terminate", hostNotConnected(owningHostLabel())));
      return;
    }
    // A stop answers only once the agent is gone — up to the daemon's SIGTERM grace — so the
    // row reads "Terminating…" until it answers (#hard-stop 1/5). Never rejects — a refused
    // signal is the attachment's `error` state. Common cause: the session already ended (e.g.
    // process exited on its own) before this click reached the daemon — the refresh below still
    // corrects the stale `isActive` that showed "Terminate" for a dead session.
    setTerminatingSessionId(sessionId);
    void signalSession(sessionId, Signal.SIGTERM, sessionToken, activeClient)
      .finally(() => {
        setTerminatingSessionId((current) => (current === sessionId ? null : current));
        // The daemon computes `isActive` from live PID liveness, not from a push update — refetch
        // so the row (and its "Terminate" button) reflects the session's actual current state.
        requestSessionsRefresh();
      });
  };

  // While the resume retry cycle has a failure to show, that notice is the failure's one place:
  // the pane's error slot stays quiet so the operator is not shown the same rejection twice.
  const paneError =
    resumeRetry.error !== null
      ? null
      : (paneFailure.error ?? (state.status === "error" ? state.error : null));

  return { paneError, resuming, reportAttachFailure, handleResume, resume, reactivate, resumeRetry, handleDelete, handleTerminate, terminatingSessionId };
}
