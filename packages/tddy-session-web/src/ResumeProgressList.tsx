import React from "react";
import { RESUME_STEP_LABELS, type ResumeProgressState } from "./resumeProgress";

/**
 * The steps a streamed resume has reported, for the Resume toast: each step's words, a check once
 * done, the running step's elapsed seconds, and the remote command in flight (`#live-truth` 2/5).
 *
 * Test ids: `resume-progress`, each step `resume-progress-step` with `data-state` running/done.
 */
export function ResumeProgressList({
  progress,
  nowMs,
}: {
  progress: ResumeProgressState;
  nowMs: number;
}): React.ReactElement | null {
  // TODO(resume-progress): implement
  void progress;
  void nowMs;
  void RESUME_STEP_LABELS;
  return null;
}
