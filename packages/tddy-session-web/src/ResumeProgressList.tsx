import React from "react";
import { Check, Loader2 } from "lucide-react";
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
  if (progress.steps.length === 0 && progress.lastRemoteCall === null) {
    return null;
  }
  return (
    <ol
      data-testid="resume-progress"
      className="mt-1.5 max-w-md space-y-1 text-left text-xs text-muted-foreground"
    >
      {progress.steps.map((step) => {
        const label = RESUME_STEP_LABELS[step.step];
        if (label === undefined) {
          return null;
        }
        return (
          <li
            key={step.step}
            data-testid="resume-progress-step"
            data-state={step.state}
            className="flex items-center gap-1.5"
          >
            {step.state === "done" ? (
              <Check className="size-3 shrink-0" aria-hidden />
            ) : (
              <Loader2 className="size-3 shrink-0 animate-spin" aria-hidden />
            )}
            <span>{label}</span>
            {step.state === "running" && (
              <span>{Math.max(0, Math.round((nowMs - step.startedAtMs) / 1000))}s</span>
            )}
          </li>
        );
      })}
      {progress.lastRemoteCall !== null && (
        <li className="truncate" title={progress.lastRemoteCall}>
          {progress.lastRemoteCall}
        </li>
      )}
    </ol>
  );
}
