/**
 * The queue's limits (`#queue-truth` 6/12): how many items may have checks running, how many sessions
 * may run, and the least free disk a host needs — the numbers that hold a ready item back. The
 * owner's control, in the queue's toolbar: a popover with one field per limit (empty is no limit) and
 * Save, which replaces the whole set.
 *
 * Test ids: `work-queue-limits` (the trigger), `work-queue-limits-ci-slots`, `-lane-cap`,
 * `-disk-floor-gib` (the fields), `work-queue-limits-save`, `work-queue-limits-error`.
 */

import React, { useEffect, useState } from "react";
import { Gauge } from "lucide-react";
import { Button } from "tddy-ui-web";
import { HoverPopover } from "./HoverPopover";
import type { QueueLimits } from "./workQueue";

const GIB = 1024 ** 3;
const FIELD_CLASS = "w-20 rounded-md border border-border bg-background px-2 py-1 text-sm";

export interface WorkQueueLimitsProps {
  /** The limits the queue stores now; absent when none is set. */
  limits: QueueLimits | undefined;
  /** Replace the queue's limits; rejects with the reason the daemon gave. */
  onSave: (limits: QueueLimits) => Promise<void>;
}

/** A field's text as a count: empty is no limit, anything else must be a whole number. */
function countOf(text: string): number | undefined | "invalid" {
  const trimmed = text.trim();
  if (trimmed === "") return undefined;
  return /^\d+$/.test(trimmed) ? Number(trimmed) : "invalid";
}

export function WorkQueueLimits({ limits, onSave }: WorkQueueLimitsProps): React.ReactElement {
  const [ciSlots, setCiSlots] = useState("");
  const [laneCap, setLaneCap] = useState("");
  const [diskFloorGib, setDiskFloorGib] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    setCiSlots(limits?.ciSlots === undefined ? "" : String(limits.ciSlots));
    setLaneCap(limits?.laneCap === undefined ? "" : String(limits.laneCap));
    setDiskFloorGib(limits?.diskFloorBytes === undefined ? "" : String(Math.round(limits.diskFloorBytes / GIB)));
  }, [limits?.ciSlots, limits?.laneCap, limits?.diskFloorBytes]);

  const save = async () => {
    const counts = [countOf(ciSlots), countOf(laneCap), countOf(diskFloorGib)];
    if (counts.includes("invalid")) {
      setError("Limits are whole numbers; leave a field empty for no limit.");
      return;
    }
    const [ci, lane, disk] = counts as (number | undefined)[];
    const next: QueueLimits = {};
    if (ci !== undefined) next.ciSlots = ci;
    if (lane !== undefined) next.laneCap = lane;
    if (disk !== undefined) next.diskFloorBytes = disk * GIB;
    setSaving(true);
    setError("");
    try {
      await onSave(next);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setSaving(false);
    }
  };

  return (
    <HoverPopover
      triggerTestId="work-queue-limits"
      triggerLabel="Queue limits"
      triggerClassName="flex h-8 flex-shrink-0 items-center gap-1 rounded-md px-1.5 text-xs hover:bg-muted data-[state=open]:bg-muted"
      contentTestId="work-queue-limits-popover"
      align="end"
      trigger={<Gauge className="h-4 w-4" aria-hidden />}
    >
      <div className="flex flex-col gap-2 p-2 text-xs">
        <label className="flex items-center justify-between gap-2">
          CI slots
          <input
            data-testid="work-queue-limits-ci-slots"
            className={FIELD_CLASS}
            inputMode="numeric"
            value={ciSlots}
            onChange={(event) => setCiSlots(event.target.value)}
          />
        </label>
        <label className="flex items-center justify-between gap-2">
          Lane cap
          <input
            data-testid="work-queue-limits-lane-cap"
            className={FIELD_CLASS}
            inputMode="numeric"
            value={laneCap}
            onChange={(event) => setLaneCap(event.target.value)}
          />
        </label>
        <label className="flex items-center justify-between gap-2">
          Disk floor (GiB)
          <input
            data-testid="work-queue-limits-disk-floor-gib"
            className={FIELD_CLASS}
            inputMode="numeric"
            value={diskFloorGib}
            onChange={(event) => setDiskFloorGib(event.target.value)}
          />
        </label>
        {error && (
          <p data-testid="work-queue-limits-error" role="alert" className="text-destructive">
            {error}
          </p>
        )}
        <Button data-testid="work-queue-limits-save" size="sm" disabled={saving} onClick={() => void save()}>
          Save limits
        </Button>
      </div>
    </HoverPopover>
  );
}
