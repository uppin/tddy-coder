/**
 * Bringing a selected session back without a second click (`#live-truth` 5/5): a was-live session
 * is resumed (`RESUME_MODE_RESUME`), a session whose target could not be asked is re-attached only
 * (`RESUME_MODE_REATTACH_ONLY`, never relaunched), once per selection, and cancelled when another
 * session is selected. A stopped session starts nothing.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-07-click-to-reactivate.md
 */

import type { ResumeMode, SessionEntry } from "tddy-client-web/gen/session_pb";
import type { ResumeProgressListener, ResumeProgressState } from "./resumeProgress";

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
 * The reactivation of `selected`, started once when it is selected and not live: `null` while
 * there is none. `retry` starts it again after a failure.
 */
export function useSessionReactivation(
  selected: SessionEntry | null,
  reactivate: Reactivate,
): { reactivation: ReactivationState | null; retry: () => void } {
  // TODO(click-to-reactivate): implement
  void selected;
  void reactivate;
  return { reactivation: null, retry: () => {} };
}
