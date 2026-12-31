/**
 * Land a range of waves, and the result per item; a refused propagation with the state and the actions
 * that fix it (`#workqueue` 14/14).
 *
 * Test ids: `work-queue-land-btn`, `work-queue-land-from`, `work-queue-land-to`, `work-queue-land-submit`,
 * `work-queue-land-result-${itemId}` (`data-outcome`: landed | propagated | stopped | skipped),
 * `work-item-propagation-refusal-${itemId}` (state and actions as text).
 */
import React, { useState } from "react";
import { PlaneLanding } from "lucide-react";

export interface LandResultView {
  itemId: string;
  outcome: "landed" | "propagated" | "stopped" | "skipped";
  detail: string;
}

export function LandWaves(props: {
  waveCount: number;
  onLand: (fromWave: number, toWave: number) => void;
  results: LandResultView[];
}) {
  const [asking, setAsking] = useState(false);
  const [from, setFrom] = useState(1);
  const [to, setTo] = useState(Math.max(1, props.waveCount));
  const waves = Array.from({ length: props.waveCount }, (_, i) => i + 1);
  const options = waves.map((w) => (
    <option key={w} value={w}>
      {w}
    </option>
  ));
  const select = "rounded border border-border bg-background px-1.5 py-0.5 text-xs";
  return (
    <div data-testid="work-queue-land" className="flex flex-col gap-1">
      <button
        type="button"
        data-testid="work-queue-land-btn"
        aria-expanded={asking}
        onClick={() => setAsking((open) => !open)}
        className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs hover:bg-muted"
      >
        <PlaneLanding className="h-4 w-4" aria-hidden />
        Land waves…
      </button>
      {asking && (
        <span className="flex flex-wrap items-center gap-1.5 px-2 pb-1 text-xs text-muted-foreground">
          from
          <select data-testid="work-queue-land-from" aria-label="First wave" className={select} value={from} onChange={(e) => setFrom(Number(e.target.value))}>
            {options}
          </select>
          to
          <select data-testid="work-queue-land-to" aria-label="Last wave" className={select} value={to} onChange={(e) => setTo(Number(e.target.value))}>
            {options}
          </select>
          <button
            type="button"
            data-testid="work-queue-land-submit"
            className="ml-auto rounded-md bg-primary px-2 py-0.5 font-medium text-primary-foreground hover:bg-primary/90"
            onClick={() => props.onLand(from, to)}
          >
            Land
          </button>
        </span>
      )}
      {props.results.length > 0 && (
        <ul className="flex flex-col gap-0.5 px-2 pb-1 text-xs">
          {props.results.map((r) => (
            <li key={`${r.itemId}-${r.outcome}`} data-testid={`work-queue-land-result-${r.itemId}`} data-outcome={r.outcome}>
              {r.itemId}: {r.outcome} — {r.detail}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function PropagationRefusal(props: { itemId: string; state: string; actions: string[] }) {
  return (
    <div data-testid={`work-item-propagation-refusal-${props.itemId}`} role="alert">
      Not propagated: the local branch is {props.state}. To fix it: {props.actions.join(", then ")}.
    </div>
  );
}
