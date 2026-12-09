/**
 * Bringing a selected session back without a second click (`#live-truth` 5/5): a was-live session
 * is resumed (`RESUME_MODE_RESUME`), a session whose target could not be asked is re-attached only
 * (`RESUME_MODE_REATTACH_ONLY`, never relaunched), once per selection, and cancelled when another
 * session is selected. A stopped session starts nothing.
 *
 * The project main entry's click is a reactivation of its own: it selects main and streams the
 * ensure (`startEnsure`), and the selection it causes starts no resume beside it — the ensure is
 * that selection's reactivation. Its progress and errors reach the same toast.
 *
 * PRD: docs/ft/web/inactive-session-activities.md § Reactivating on selection
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { ResumeMode, SessionLiveness, type SessionEntry } from "tddy-client-web/gen/session_pb";
import { rpcFailureText } from "tddy-client-web";
import { livenessOf } from "./utils/sessionLiveness";
import {
  NO_RESUME_PROGRESS,
  resumeProgressAfter,
  type ResumeProgressListener,
  type ResumeProgressState,
} from "./resumeProgress";

/** A reactivation, as the Resume toast shows it. */
export interface ReactivationState {
  sessionId: string;
  mode: ResumeMode;
  /** "Resuming…" for a was-live session, "Reconnecting…" for a disconnected one. */
  message: string;
  progress: ResumeProgressState;
  /** Why it failed; null while it runs or once it succeeded. */
  error: string | null;
  running: boolean;
}

/** Streams the reactivation of `sessionId` in `mode`, reporting each event; rejects with why. */
export type Reactivate = (
  sessionId: string,
  mode: ResumeMode,
  onProgress: ResumeProgressListener,
  signal: AbortSignal,
) => Promise<void>;

/**
 * The project main entry's ensure (`#live-truth` 5/5): streams the ensure of `projectId` — the
 * click's own way of bringing main back — reporting each event; rejects with why it did not land.
 */
export type EnsureHome = (
  projectId: string,
  onProgress: ResumeProgressListener,
  signal: AbortSignal,
) => Promise<void>;

const RESUMING_MESSAGE = "Resuming…";
const RECONNECTING_MESSAGE = "Reconnecting…";
const ENSURING_MAIN_MESSAGE = "Ensuring main…";

function messageFor(mode: ResumeMode): string {
  return mode === ResumeMode.REATTACH_ONLY ? RECONNECTING_MESSAGE : RESUMING_MESSAGE;
}

/** The resume mode a selected session's liveness asks for; `null` — a stopped session starts nothing. */
function modeFor(session: SessionEntry): ResumeMode | null {
  if (session.isActive) return null;
  switch (livenessOf(session)) {
    case SessionLiveness.WAS_LIVE:
      return ResumeMode.RESUME;
    case SessionLiveness.UNREACHABLE:
      return ResumeMode.REATTACH_ONLY;
    default:
      return null;
  }
}

/**
 * The reactivation of `selected`, started once when it is selected and not live: `null` while
 * there is none. `retry` starts it again after a failure.
 */
export function useSessionReactivation(
  selected: SessionEntry | null,
  reactivate: Reactivate,
  ensureHome?: EnsureHome,
): {
  reactivation: ReactivationState | null;
  retry: () => void;
  /**
   * Start the project main's ensure as its selection's reactivation — begun in the entry's click,
   * before the selection it causes lands, so that selection starts no resume of its own beside it.
   * Requires the `ensureHome` runner.
   */
  startEnsure: (sessionId: string, projectId: string) => void;
} {
  const [reactivation, setReactivation] = useState<ReactivationState | null>(null);
  // The reactivation in flight, holding the `AbortSignal` that cancels it. Cleared once it settles;
  // a failed one lives on in `reactivation` as the toast's error and Retry.
  const flightRef = useRef<{ sessionId: string; controller: AbortController } | null>(null);
  // The last reactivation begun, for `retry`. A selection that moved on has no retry.
  const lastRef = useRef<{
    sessionId: string;
    mode: ResumeMode;
    message: string;
    run: (onProgress: ResumeProgressListener, signal: AbortSignal) => Promise<void>;
  } | null>(null);
  // Whatever the latest render selected, read by the selection effect below without making every
  // listing refresh re-run it.
  const selectedRef = useRef(selected);
  selectedRef.current = selected;
  const reactivateRef = useRef(reactivate);
  reactivateRef.current = reactivate;
  const ensureHomeRef = useRef(ensureHome);
  ensureHomeRef.current = ensureHome;

  /** Begin `run` as `sessionId`'s reactivation, cancelling whatever ran before it. */
  const begin = useCallback(
    (
      sessionId: string,
      mode: ResumeMode,
      message: string,
      run: (onProgress: ResumeProgressListener, signal: AbortSignal) => Promise<void>,
    ) => {
      flightRef.current?.controller.abort();
      const controller = new AbortController();
      flightRef.current = { sessionId, controller };
      lastRef.current = { sessionId, mode, message, run };
      setReactivation({
        sessionId,
        mode,
        message,
        progress: NO_RESUME_PROGRESS,
        error: null,
        running: true,
      });
      void run((event) => {
        if (controller.signal.aborted) return;
        setReactivation((current) =>
          current !== null && current.sessionId === sessionId
            ? { ...current, progress: resumeProgressAfter(current.progress, event, Date.now()) }
            : current,
        );
      }, controller.signal)
        .then(() => {
          if (controller.signal.aborted) return;
          if (flightRef.current?.controller === controller) flightRef.current = null;
          // It landed: the pane goes live and the toast has nothing left to say.
          setReactivation(null);
        })
        .catch((err: unknown) => {
          if (controller.signal.aborted) return;
          if (flightRef.current?.controller === controller) flightRef.current = null;
          setReactivation((current) =>
            current !== null && current.sessionId === sessionId
              ? { ...current, running: false, error: rpcFailureText(err) }
              : current,
          );
        });
    },
    [],
  );

  const selectedSessionId = selected?.sessionId ?? null;
  useEffect(() => {
    const current = selectedRef.current;
    if (current === null || current.sessionId !== selectedSessionId) return;
    // A reactivation begun for this selection already — the project main entry's ensure, begun in
    // its click — is this selection's reactivation, not a second one beside it.
    const flight = flightRef.current;
    if (flight !== null && flight.sessionId === selectedSessionId) return;
    // Whatever ran for the previous selection is cancelled, and its toast is not carried over.
    flightRef.current?.controller.abort();
    flightRef.current = null;
    setReactivation(null);
    const mode = modeFor(current);
    if (mode === null) return; // live, or stopped: nothing starts
    begin(
      selectedSessionId,
      mode,
      messageFor(mode),
      (onProgress, signal) => reactivateRef.current(selectedSessionId, mode, onProgress, signal),
    );
  }, [selectedSessionId, begin]);

  // The stream of a reactivation still in flight when the hook's owner goes away is stopped with it.
  useEffect(() => () => flightRef.current?.controller.abort(), []);

  const retry = useCallback(() => {
    const last = lastRef.current;
    if (last === null) return; // nothing has failed yet
    if (flightRef.current !== null) return; // one is already running
    if (selectedRef.current?.sessionId !== last.sessionId) return; // a selection that moved on has no retry
    begin(last.sessionId, last.mode, last.message, last.run);
  }, [begin]);

  const startEnsure = useCallback(
    (sessionId: string, projectId: string) => {
      const ensure = ensureHomeRef.current;
      if (ensure === undefined) {
        throw new Error("useSessionReactivation was given no ensure runner, so main cannot be ensured");
      }
      // The ensure is the main's resume through the ensure RPC; the toast reads it as its own words.
      begin(
        sessionId,
        ResumeMode.RESUME,
        ENSURING_MAIN_MESSAGE,
        (onProgress, signal) => ensure(projectId, onProgress, signal),
      );
    },
    [begin],
  );

  return { reactivation, retry, startEnsure };
}
