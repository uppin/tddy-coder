/**
 * What a streamed resume has done so far, folded from its events (`#live-truth` 2/5): the steps it
 * reported in the order they began, each running or done, and the remote command it ran last.
 *
 * PRD: docs/ft/daemon/1-WIP/PRD-2026-12-07-resume-progress.md
 */

import type { ResumeSessionEvent } from "tddy-client-web/gen/session_pb";
import { StartPhase_Step } from "tddy-client-web/gen/session_pb";

/** One step of a resume, as the toast lists it. */
export interface ResumeStep {
  step: StartPhase_Step;
  state: "running" | "done";
  /** When the step began, for the running step's elapsed time. */
  startedAtMs: number;
}

export interface ResumeProgressState {
  steps: ResumeStep[];
  /** The last command the resume ran on its target, as the daemon named it; null on a host resume. */
  lastRemoteCall: string | null;
}

/** Each step's words in the toast. */
export const RESUME_STEP_LABELS: Partial<Record<StartPhase_Step, string>> = {
  [StartPhase_Step.REATTACH]: "Re-attaching the tmux session",
  [StartPhase_Step.SESSION_FILES]: "Placing the session's files",
  [StartPhase_Step.AGENT]: "Starting the agent",
  [StartPhase_Step.WORKTREE]: "Updating the worktree",
};

/** Nothing reported yet. */
export const NO_RESUME_PROGRESS: ResumeProgressState = { steps: [], lastRemoteCall: null };

/** A listener for a streamed resume's events, as they arrive. */
export type ResumeProgressListener = (event: ResumeSessionEvent) => void;

/**
 * `state` after `event`, received at `nowMs`: a phase BEGIN appends its step running, its END marks
 * it done; a remote call becomes the last one; anything else leaves the state as it was.
 */
export function resumeProgressAfter(
  state: ResumeProgressState,
  event: ResumeSessionEvent,
  nowMs: number,
): ResumeProgressState {
  // TODO(resume-progress): implement
  void event;
  void nowMs;
  return state;
}
