import { Button } from "tddy-ui-web";

export interface ResumeRetryNoticeProps {
  /** Why the last resume attempt failed. */
  error: string | null;
  /** Whole seconds until the next attempt fires; `null` while one is in flight. */
  nextAttemptInSeconds: number | null;
  /** Stops the retry cycle — no further attempt fires. */
  onCancel: () => void;
}

/**
 * What a failing resume says while its retry cycle runs (n59 point 5): the current error, when
 * the next attempt is due, and a Cancel that stops the cycle. Rendered by the drawer beside its
 * other notices, in the pane-error's place — the failure is said in one place, not two.
 */
export function ResumeRetryNotice({
  error,
  nextAttemptInSeconds,
  onCancel,
}: ResumeRetryNoticeProps) {
  return (
    <div
      data-testid="resume-retry-notice"
      className="flex items-center gap-2 rounded-md border border-border bg-background/95 px-3 py-1.5 shadow-sm"
    >
      <span data-testid="resume-retry-error" className="text-xs text-muted-foreground">
        {error}
      </span>
      {nextAttemptInSeconds !== null && (
        <span
          data-testid="resume-retry-countdown"
          className="text-xs text-muted-foreground/70"
        >
          retrying in {nextAttemptInSeconds}s
        </span>
      )}
      <Button size="sm" variant="ghost" data-testid="resume-retry-cancel-btn" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}
