import React, { useState } from "react";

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
 * A row's status menu, in the summary header so it is reachable without expanding the row.
 *
 * Choosing any settable kind calls {@link WorkItemStatusControlProps.onSetStatus} at once; choosing
 * `blocked` first asks for a reason — a blocked row nobody can act on is worse than no status — and
 * applies only through the Apply button, which stays disabled while the reason is blank. Choosing
 * `derived` clears an explicit status so the queue's own reading takes over again.
 */
export function WorkItemStatusControl({
  itemId,
  status,
  started = false,
  onSetStatus,
}: WorkItemStatusControlProps) {
  // The kind the menu currently shows. An explicit status that is one of the settable kinds is
  // shown as chosen; anything else (a derived status, no status) shows the queue's current reading
  // in words — never blank.
  const current = status && SETTABLE_KINDS.includes(status.kind as never) ? status.kind : "";
  // The words the menu's resting entry reads: a derived status in words ("ready to merge",
  // "needs repoint"), "not started" for an item with neither branch nor status, "derived"
  // otherwise — the queue's own reading, whatever it is.
  const currentReading = status && !SETTABLE_KINDS.includes(status.kind as never)
    ? status.kind.replace(/-/g, " ")
    : status || started
      ? "derived"
      : "not started";
  const [chosen, setChosen] = useState<string>(current);
  const [note, setNote] = useState<string>("");
  const effective = chosen === "" ? current : chosen;
  const askingReason = effective === "blocked" && current !== "blocked";

  if (!onSetStatus) {
    return null;
  }
  return (
    <>
      <select
        data-testid={`work-item-status-select-${itemId}`}
        value={effective}
        onChange={(event) => {
          const kind = event.target.value;
          setChosen(kind);
          if (kind !== "" && kind !== "blocked") {
            onSetStatus(itemId, kind, undefined);
          }
        }}
        aria-label={`Status of ${itemId}`}
        className="h-6 min-w-0 max-w-24 flex-shrink rounded border border-border bg-background px-1 text-xs"
      >
        <option value="">{currentReading}</option>
        {SETTABLE_KINDS.map((kind) => (
          <option key={kind} value={kind}>
            {KIND_LABELS[kind] ?? kind}
          </option>
        ))}
        <option value="derived">derived</option>
      </select>
      {askingReason && (
        <span className="flex flex-shrink-0 items-center gap-1">
          <input
            data-testid={`work-item-status-note-${itemId}`}
            type="text"
            placeholder="why?"
            value={note}
            onChange={(event) => setNote(event.target.value)}
            aria-label={`Reason for blocking ${itemId}`}
            className="h-6 w-28 rounded border border-border bg-background px-1 text-xs"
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
    </>
  );
}
