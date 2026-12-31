/**
 * The operator's view of an orchestrator's pending waits: a count at the top of the Work queue pane,
 * whose dropdown lists each wait — what it waits for and since when — with a Cancel button.
 *
 * A wait is one `WaitSessionWatchEvents` stream the orchestrator holds open; the indicator itself
 * knows nothing about orchestrators — any session's pane can mount it over that session's waits.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md
 */

import React, { useState } from "react";

/** One pending wait as the indicator shows it. */
export interface PendingWaitView {
  waitId: string;
  /** The orchestrator session waiting. */
  ownerSessionId: string;
  watchIds: string[];
  sessionIds: string[];
  kinds: string[];
  startedAtUnixMs: number;
  deadlineUnixMs: number;
}

export interface PendingWaitsIndicatorProps {
  waits: ReadonlyArray<PendingWaitView>;
  /** The clock the "since" is worded against. */
  nowUnixMs: number;
  onCancel: (waitId: string) => void;
}

/** How long the wait has been waiting, whole units down: `30 s`, `5 min`, `2 h 5 min`. */
function since(startedAtUnixMs: number, nowUnixMs: number): string {
  const seconds = Math.max(0, Math.floor((nowUnixMs - startedAtUnixMs) / 1000));
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

/** What the wait waits for: its watches, and what its calls pick of them. */
function waitsFor(wait: PendingWaitView): string {
  const watches = `${wait.watchIds.length} watch${wait.watchIds.length === 1 ? "" : "es"}`;
  const kinds = wait.kinds.length === 0 ? "every kind" : wait.kinds.join(", ");
  const sessions =
    wait.sessionIds.length === 0 ? "every session" : `sessions ${wait.sessionIds.join(", ")}`;
  return `${watches} — ${kinds} — ${sessions}`;
}

export function PendingWaitsIndicator({
  waits,
  nowUnixMs,
  onCancel,
}: PendingWaitsIndicatorProps): React.ReactElement | null {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative inline-block">
      <button
        type="button"
        data-testid="pending-waits-indicator"
        aria-expanded={open}
        onClick={() => setOpen((wasOpen) => !wasOpen)}
        className="flex items-center gap-1.5 rounded-md border border-border bg-background px-2 py-1 text-xs text-muted-foreground hover:bg-muted"
      >
        <span data-testid="pending-waits-count" className="font-semibold">
          {waits.length}
        </span>
        <span>pending {waits.length === 1 ? "wait" : "waits"}</span>
      </button>
      {open && (
        <PendingWaitsList waits={waits} nowUnixMs={nowUnixMs} onCancel={onCancel} className="absolute left-0 z-10 mt-1 w-80 rounded-md border border-border bg-background p-1 shadow-md" />
      )}
    </div>
  );
}

/** The waits, one per line with its Cancel — the indicator's dropdown, and the Work Queue bar's popover. */
export function PendingWaitsList({
  waits,
  nowUnixMs,
  onCancel,
  className,
}: PendingWaitsIndicatorProps & { className?: string }): React.ReactElement {
  return (
    <ul
      data-testid="pending-waits-dropdown"
      className={className}
    >
      {waits.map((wait) => (
        <li
          key={wait.waitId}
          data-testid={`pending-wait-${wait.waitId}`}
          className="flex items-center justify-between gap-2 rounded px-2 py-1.5 text-xs hover:bg-muted"
        >
          <span className="min-w-0 flex-1">
            <span className="block truncate text-foreground">{waitsFor(wait)}</span>
            <span className="block text-muted-foreground">
              waiting {since(wait.startedAtUnixMs, nowUnixMs)}
            </span>
          </span>
          <button
            type="button"
            data-testid={`pending-wait-cancel-${wait.waitId}`}
            className="rounded border border-border px-2 py-0.5 text-xs hover:bg-muted"
            onClick={() => onCancel(wait.waitId)}
          >
            Cancel
          </button>
        </li>
      ))}
    </ul>
  );
}
