import { useCallback, useEffect, useRef, useState } from "react";
import type { AttachClaim } from "./attachClaim";
import { AttachRetryTracker } from "./attachRetry";

/**
 * The bookkeeping the sessions drawer's activation, liveness and resume paths share: the attach
 * claim and its retry, the list-snapshot counter, which session was activated, and the not-found
 * state for a deep link that names no known session.
 */
export function useSessionsDrawerAttachClaims() {
  // The attach already taken for the selected session's *current live epoch*. Written by the
  // activation effect (selection), the liveness effect (a selected session that comes alive) and
  // `handleResume`, so no two of them can fire a `ConnectSession` for the same session.
  //
  // "Live epoch" is the load-bearing part: the claim is dropped once a *later* list snapshot reports
  // the session dormant. A session can die and be resumed repeatedly without the selection ever
  // changing, and each revival owes a fresh attach — a claim that only reset on selection change
  // would strand every resume after the first on an empty pane.
  const attachClaimRef = useRef<AttachClaim | null>(null);
  // The bounded backoff a failed attach (or a dropped terminal feed) is retried with. The drawer
  // follows `WatchSessions`, so a quiet live session produces no next list snapshot to retry on:
  // this tracker is what re-triggers the attach instead. It doubles the shared reconnect delay
  // and stops at its bound — see `attachRetry.ts`.
  const attachRetryRef = useRef<AttachRetryTracker | null>(null);
  attachRetryRef.current ??= new AttachRetryTracker();
  const attachRetry = attachRetryRef.current;
  const attachRetryTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  // Bumped when a retry timer comes due, so the liveness effect re-runs and re-attaches a session
  // whose claim the failure gave back — no list snapshot needs to arrive for it.
  const [attachRetryGeneration, setAttachRetryGeneration] = useState(0);

  const clearAttachRetryTimer = () => {
    if (attachRetryTimerRef.current !== null) {
      clearTimeout(attachRetryTimerRef.current);
      attachRetryTimerRef.current = null;
    }
  };

  /** Stop any owed retry, for `sessionId` when named, or for whichever session is pending. */
  const cancelAttachRetry = useCallback((sessionId?: string) => {
    if (sessionId !== undefined && attachRetry.pendingSessionId !== sessionId) return;
    clearAttachRetryTimer();
    attachRetry.cancel(sessionId);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const scheduleAttachRetryTimer = useCallback((sessionId: string, delayMs: number) => {
    clearAttachRetryTimer();
    if (typeof document !== "undefined" && document.visibilityState === "hidden") {
      attachRetry.cancel(sessionId);
      return;
    }
    attachRetryTimerRef.current = setTimeout(() => {
      attachRetryTimerRef.current = null;
      if (typeof document !== "undefined" && document.visibilityState === "hidden") {
        attachRetry.cancel(sessionId);
        return;
      }
      setAttachRetryGeneration((generation) => generation + 1);
    }, delayMs);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /**
   * Owed a re-attach for `sessionId` — its terminal feed dropped while it stays live — on the
   * same bounded backoff a failed attach gets. Gives the claim back (when this session holds
   * it) so the liveness effect the timer re-triggers is free to attach.
   */
  const scheduleAttachRetry = useCallback(
    (sessionId: string) => {
      const delay = attachRetry.recordFailure(sessionId);
      if (delay === null) return;
      if (attachClaimRef.current?.sessionId === sessionId) attachClaimRef.current = null;
      scheduleAttachRetryTimer(sessionId, delay);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [scheduleAttachRetryTimer],
  );

  /**
   * What a finished `ConnectSession` owes the attach claim.
   *
   * A failed attach took nothing, so its claim is given back and the attach is retried on the
   * bounded backoff — a live session offers no Resume to recover by, and under `WatchSessions`
   * no next list snapshot is owed to a quiet session. Past the bound the claim is kept, so a
   * persistent failure stays on the `error` status and inspector instead of spinning a
   * `ConnectSession` per delay. A landed attach resets the backoff.
   */
  const settleAttach = useCallback(
    (sessionId: string, attached: boolean) => {
      if (attached) {
        clearAttachRetryTimer();
        attachRetry.recordSuccess(sessionId);
        return;
      }
      const delay = attachRetry.recordFailure(sessionId);
      if (delay === null) return;
      if (attachClaimRef.current?.sessionId === sessionId) attachClaimRef.current = null;
      scheduleAttachRetryTimer(sessionId, delay);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [scheduleAttachRetryTimer],
  );

  // A hidden tab stops the retry: nobody is looking, and a tab shown again opens a fresh watch
  // whose snapshot re-runs the liveness effect for a claim already given back. Timers also die
  // with the hook.
  useEffect(() => {
    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") cancelAttachRetry();
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      clearAttachRetryTimer();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // Bumped once per session-list snapshot, so an attach claim can record which snapshot it was taken
  // under. Without it a resume could not be told apart from a stale dormant reading: `ResumeSession`
  // returns before the daemon's next `ListSessions`, so the list keeps reporting the session dormant
  // for up to one poll after the attach is already established.
  const listGenerationRef = useRef(0);
  // The session id the activation effect below has already run for. Keyed on the id (not a one-shot
  // boolean) so an inbound URL change — Back, a pasted link — activates the newly named session,
  // while a re-render for the same id does not re-connect it.
  const activatedSessionIdRef = useRef<string | null>(null);
  // Whether the activation effect has run at all. The first activation honours an `?inspector=` the
  // URL already carried (a deep link asked for that tab); later ones recompute the default for the
  // newly selected session, as selecting a session in the drawer has always done.
  const firstActivationPendingRef = useRef(true);
  // The session this screen just created and navigated to. `StartSession` returns before the list
  // refresh that carries the new session lands, so until then its absence from an already-loaded
  // list means "not listed yet", not "unknown" — the activation effect waits for it instead.
  const awaitingCreatedSessionIdRef = useRef<string | null>(null);
  // A deep link (`#/sessions/:id`) that resolves to no known session after the list loads shows a
  // not-found state instead of silently no-opping. Driven by local state so it dismisses on Home
  // without depending on a hash change.
  const [unknownSession, setUnknownSession] = useState(false);

  return {
    attachClaimRef,
    settleAttach,
    scheduleAttachRetry,
    cancelAttachRetry,
    attachRetryGeneration,
    attachRetry,
    listGenerationRef,
    activatedSessionIdRef,
    firstActivationPendingRef,
    awaitingCreatedSessionIdRef,
    unknownSession,
    setUnknownSession,
  };
}

export type SessionsDrawerAttachClaims = ReturnType<typeof useSessionsDrawerAttachClaims>;
