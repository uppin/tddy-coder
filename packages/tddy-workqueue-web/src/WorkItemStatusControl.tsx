import React, { useState } from "react";
import { Check } from "lucide-react";

/**
 * The status kinds a row's menu offers, in the order the daemon's `ExplicitStatus::ALL` lists them,
 * then the clear word. Exactly the settable set — the derived kinds (`needs-repoint`, …) are the
 * queue's own reading and no menu offers them.
 */
const SETTABLE_KINDS = ["done", "on-hold", "blocked", "merged", "closed"] as const;

/** The words a menu option reads, where the kind's own spelling is not the operator's wording. */
const KIND_LABELS: Record<string, string> = {
  "on-hold": "on hold",
};

export interface WorkItemStatusControlProps {
  itemId: string;
  /** The item's current status, or null when derivation speaks for it. */
  status: { kind: string; note: string | null } | null;
  /**
   * True when the item owns a branch — the line between "not started" (no branch, no status) and
   * "derived" (a branch whose reading the queue derives).
   */
  started?: boolean;
  /** Set the named status (a `blocked` one carries its reason), or clear it with kind `derived`. */
  onSetStatus?: (itemId: string, kind: string, note?: string) => void;
}

/**
 * The "Set status" section of a row's "⋯" menu: the item's current reading, then one entry per
 * settable kind and `derived`, the current one checked.
 *
 * Choosing any settable kind calls {@link WorkItemStatusControlProps.onSetStatus} at once; choosing
 * `blocked` first asks for a reason — a blocked row nobody can act on is worse than no status — and
 * applies only through the Apply button, which stays disabled while the reason is blank. Choosing
 * `derived` clears an explicit status so the queue's own reading takes over again.
 *
 * Test ids: `work-item-status-current-<id>` (the reading, never blank),
 * `work-item-status-option-<id>-<kind>` (`aria-checked`), `work-item-status-note-<id>`,
 * `work-item-status-apply-<id>`.
 */
export function WorkItemStatusControl({
  itemId,
  status,
  started = false,
  onSetStatus,
}: WorkItemStatusControlProps) {
  // An explicit status that is one of the settable kinds is the checked entry; anything else (a
  // derived status, no status) is read in words — never blank.
  const current = status && SETTABLE_KINDS.includes(status.kind as never) ? status.kind : "";
  // The words the current reading takes: the kind's own label when explicit, a derived status in
  // words ("ready to merge", "needs repoint"), "not started" for an item with neither branch nor
  // status, "derived" otherwise — the queue's own reading, whatever it is.
  const currentReading = current
    ? (KIND_LABELS[current] ?? current)
    : status
      ? status.kind.replace(/-/g, " ")
      : started
        ? "derived"
        : "not started";
  const [askingReason, setAskingReason] = useState(false);
  const [note, setNote] = useState<string>("");

  if (!onSetStatus) {
    return null;
  }
  const choose = (kind: string) => {
    if (kind === "blocked" && current !== "blocked") {
      setAskingReason(true);
      return;
    }
    setAskingReason(false);
    onSetStatus(itemId, kind, undefined);
  };
  return (
    <div role="group" aria-label={`Status of ${itemId}`} className="flex flex-col gap-0.5">
      <div className="flex items-baseline justify-between gap-2 px-2 pt-1 text-xs">
        <span className="font-semibold uppercase tracking-wide text-muted-foreground">Set status</span>
        <span data-testid={`work-item-status-current-${itemId}`} className="truncate text-muted-foreground">
          {currentReading}
        </span>
      </div>
      {[...SETTABLE_KINDS, "derived" as const].map((kind) => {
        const checked = kind === "derived" ? current === "" : current === kind;
        return (
          <button
            key={kind}
            type="button"
            role="menuitemradio"
            aria-checked={checked}
            data-testid={`work-item-status-option-${itemId}-${kind}`}
            onClick={() => choose(kind)}
            className="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-xs hover:bg-muted"
          >
            <Check className={`h-3.5 w-3.5 ${checked ? "" : "invisible"}`} aria-hidden />
            {kind === "derived" ? "derived (clear)" : (KIND_LABELS[kind] ?? kind)}
          </button>
        );
      })}
      {askingReason && (
        <span className="flex items-center gap-1 px-2 pb-1">
          <input
            data-testid={`work-item-status-note-${itemId}`}
            type="text"
            placeholder="why blocked?"
            value={note}
            onChange={(event) => setNote(event.target.value)}
            aria-label={`Reason for blocking ${itemId}`}
            className="h-6 min-w-0 flex-1 rounded border border-border bg-background px-1 text-xs"
          />
          <button
            type="button"
            data-testid={`work-item-status-apply-${itemId}`}
            disabled={note.trim().length === 0}
            onClick={() => onSetStatus(itemId, "blocked", note.trim())}
            className="h-6 flex-shrink-0 rounded border border-border bg-background px-2 text-xs hover:bg-muted disabled:cursor-not-allowed disabled:opacity-50"
          >
            Apply
          </button>
        </span>
      )}
    </div>
  );
}
