import React from "react";
import { Loader2, X } from "lucide-react";
import { cn } from "tddy-ui-web";
import type { SessionStart } from "./sessionStarts";

/**
 * One start in the session list (`#start-tab` 4/8), in its project's group above the sessions:
 * a spinner and its latest progress line while it runs (`sessions-start-spinner-<taskId>`,
 * `sessions-start-latest-<taskId>`), its error and a dismiss control once it failed or was cancelled
 * (`sessions-start-error-<taskId>`, `sessions-start-dismiss-<taskId>`), and Ready once it succeeded
 * (`sessions-start-ready-<taskId>`). The row is `sessions-start-row-<taskId>`, its phase in
 * `data-state`; a cancelled start says so and shows no error, with the same ×.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */
export function SessionStartRow(props: {
  start: SessionStart;
  /** Dismisses a failed or cancelled start on its host. */
  onDismiss: (start: SessionStart) => void;
  /** Why the last dismiss was refused, shown in place of the error; `null` when it was not. */
  dismissRefusal?: string | null;
  /** Opens the start's view (`#start-tab` 5/8): the row is a link to its Progress tab. */
  onOpen?: (start: SessionStart) => void;
}): React.ReactElement | null {
  const { start, onDismiss, dismissRefusal, onOpen } = props;
  const taskId = start.taskId;
  const errorText = dismissRefusal ?? (start.state === "failed" ? start.error : null);

  return (
    <div
      data-testid={`sessions-start-row-${taskId}`}
      data-state={start.state}
      onClick={onOpen ? () => onOpen(start) : undefined}
      className={`flex items-center gap-2 px-3 py-2 rounded-md text-sm${onOpen ? " cursor-pointer hover:bg-muted" : ""}`}
    >
      {start.state === "running" && (
        <Loader2
          data-testid={`sessions-start-spinner-${taskId}`}
          className="h-3.5 w-3.5 shrink-0 animate-spin text-muted-foreground"
          aria-hidden
        />
      )}
      <span className="truncate flex-1">{start.label}</span>
      {start.state === "running" && (
        <span
          data-testid={`sessions-start-latest-${taskId}`}
          className="min-w-0 truncate text-xs text-muted-foreground"
        >
          {start.latestLine}
        </span>
      )}
      {start.state === "cancelled" && <span className="shrink-0 text-xs text-muted-foreground">Cancelled</span>}
      {start.state === "succeeded" && (
        <span data-testid={`sessions-start-ready-${taskId}`} className="shrink-0 text-xs text-muted-foreground">
          Ready
        </span>
      )}
      {errorText && (
        <span
          data-testid={`sessions-start-error-${taskId}`}
          className={cn("min-w-0 truncate text-xs", start.state === "failed" ? "text-destructive" : "text-muted-foreground")}
        >
          {errorText}
        </span>
      )}
      {(start.state === "failed" || start.state === "cancelled") && (
        <button
          type="button"
          data-testid={`sessions-start-dismiss-${taskId}`}
          onClick={(event) => {
            event.stopPropagation();
            onDismiss(start);
          }}
          className="shrink-0 p-0.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
          title="Dismiss"
          aria-label={`Dismiss ${start.label}`}
        >
          <X className="h-3.5 w-3.5" aria-hidden />
        </button>
      )}
    </div>
  );
}
