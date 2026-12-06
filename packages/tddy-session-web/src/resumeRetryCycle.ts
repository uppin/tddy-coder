import { useCallback, useEffect, useRef, useState } from "react";
import { rpcFailureText } from "tddy-client-web";
import { retryBackoffMs } from "tddy-terminal-web";

/**
 * The resume retry cycle (n59 point 5): a failed resume is not a dead end. The attempt re-fires
 * on the same capped exponential back-off with jitter the terminal claim uses — 1 s doubling to
 * 30 s — until it lands, the selection moves to another session, or the operator cancels it.
 * While the cycle runs it says where it stands: the current error and when the next attempt is
 * due (`ResumeRetryNotice` renders both), and the resume button spins for as long as an attempt
 * is in flight (`ResumeButton`).
 */
export interface ResumeRetryCycle {
  /** Why the last resume attempt failed — `null` while none has, cleared when one succeeds or
   *  the cycle is cancelled. */
  readonly error: string | null;
  /** Whole seconds until the next attempt fires; `null` while no retry is pending. */
  readonly nextAttemptInSeconds: number | null;
  /** Whether a resume attempt is in flight right now — the resume button's spinner. */
  readonly running: boolean;
  /** Start (or restart) the cycle for `sessionId`: the first attempt fires at once. */
  start(sessionId: string): void;
  /** Stop the cycle: no further attempt fires, and what it said goes. */
  cancel(): void;
}

export function useResumeRetryCycle(
  /** The resume action to retry. Read at call time, so the caller may pass a fresh closure
   *  every render. */
  resume: (sessionId: string) => Promise<void>,
  /** The session the cycle belongs to; the cycle is cancelled when it changes — a retry owed to
   *  a session the operator is no longer looking at is noise, and the surfaces showing it are
   *  gone. */
  sessionId: string | null,
): ResumeRetryCycle {
  const [error, setError] = useState<string | null>(null);
  const [dueAt, setDueAt] = useState<number | null>(null);
  const [running, setRunning] = useState(false);
  const [now, setNow] = useState(() => Date.now());
  const attemptRef = useRef(0);
  // The attempt generation: bumped by `start` and `cancel`, so a settle from an attempt the
  // cycle has moved past (a slow resume landing after a cancel) changes nothing.
  const generationRef = useRef(0);
  const retryTimerRef = useRef<number | null>(null);
  const countdownTimerRef = useRef<number | null>(null);
  const resumeRef = useRef(resume);
  useEffect(() => {
    resumeRef.current = resume;
  });

  const clearTimers = useCallback(() => {
    if (retryTimerRef.current !== null) clearTimeout(retryTimerRef.current);
    if (countdownTimerRef.current !== null) clearInterval(countdownTimerRef.current);
    retryTimerRef.current = null;
    countdownTimerRef.current = null;
  }, []);

  const stop = useCallback(() => {
    generationRef.current += 1;
    clearTimers();
    setError(null);
    setDueAt(null);
    setRunning(false);
  }, [clearTimers]);

  const runAttempt = useCallback(
    (targetId: string, generation: number) => {
      clearTimers();
      setRunning(true);
      setDueAt(null);
      resumeRef.current(targetId).then(
        () => {
          if (generation !== generationRef.current) return;
          stop();
        },
        (err: unknown) => {
          if (generation !== generationRef.current) return;
          clearTimers();
          setError(rpcFailureText(err));
          const delay = retryBackoffMs((attemptRef.current += 1));
          const at = Date.now();
          setNow(at);
          setDueAt(at + delay);
          setRunning(false);
          retryTimerRef.current = window.setTimeout(() => runAttempt(targetId, generation), delay);
          countdownTimerRef.current = window.setInterval(() => setNow(Date.now()), 500);
        },
      );
    },
    [clearTimers, stop],
  );

  const start = useCallback(
    (targetId: string) => {
      generationRef.current += 1;
      attemptRef.current = 0;
      clearTimers();
      setError(null);
      runAttempt(targetId, generationRef.current);
    },
    [clearTimers, runAttempt],
  );

  const cancel = useCallback(() => stop(), [stop]);

  // A cycle is about the session it started for: a selection change cancels it, as does the
  // surface going away.
  useEffect(() => {
    stop();
  }, [sessionId, stop]);
  useEffect(() => stop, [stop]);

  const nextAttemptInSeconds =
    dueAt === null ? null : Math.max(0, Math.ceil((dueAt - now) / 1_000));

  return { error, nextAttemptInSeconds, running, start, cancel };
}
