/**
 * The Hosts section at the top of the Work Queue pane (`#host-roster` 10/10): a row per roster host —
 * label, kind, origin ("auto · 2 sessions" / "manual"), state chip (with the unreachable reason),
 * "stops 18:30 · in 2 h" with Extend +1 h / +4 h and Cancel when advertised, Start / Stop when
 * advertised and applicable, free disk (low marked, measured-at age when stale), Remove — a running
 * start/stop shown inline through `renderTaskOutput`, and an Add host picker.
 *
 * Test ids: `hosts-roster`, `hosts-roster-row-<hostId>` and its `-state`, `-shutdown`, `-extend-1h`,
 * `-extend-4h`, `-cancel-shutdown`, `-start`, `-stop`, `-disk`, `-remove`, `-task-output`;
 * `hosts-roster-add`, `hosts-roster-add-option-<hostId>`, `hosts-roster-error`.
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import type React from "react";
import { useMemo } from "react";
import { AddRosterHostPicker } from "./AddRosterHostPicker";
import { HostsRosterRow } from "./HostsRosterRow";
import { EXTEND_STEP_MS, type AddableHostView, type RosterHostRowView } from "./hostsRosterView";

/** One hour, the smaller Extend step. */
export { EXTEND_STEP_MS };

export interface HostsRosterSectionProps {
  hosts: ReadonlyArray<RosterHostRowView>;
  /** Hosts the operator can add (not on the roster yet). */
  candidates: ReadonlyArray<AddableHostView>;
  /** The clock "in 2 h" / "measured 6 min ago" are worded against. */
  nowUnixMs: number;
  /** Why the roster could not be read; `null` while it can. */
  error: string | null;
  onAdd(hostId: string): void;
  onRemove(hostId: string): void;
  onStart(hostId: string): void;
  onStop(hostId: string): void;
  onExtend(hostId: string, byMs: number): void;
  onCancelShutdown(hostId: string): void;
  /** The live output of a running start/stop task (the pane passes `TaskLogView`). */
  renderTaskOutput(task: { taskId: string; daemonInstanceId: string }): React.ReactNode;
}

export function HostsRosterSection(props: HostsRosterSectionProps): React.ReactElement {
  const {
    hosts,
    candidates,
    nowUnixMs,
    error,
    onAdd,
    onRemove,
    onStart,
    onStop,
    onExtend,
    onCancelShutdown,
    renderTaskOutput,
  } = props;
  // A candidate already on the roster is never offered: the pane's hook filters its listing, and
  // this repeats the subtraction so the picker stays honest between a listing and the roster event
  // that follows an add.
  const rosterHostIds = useMemo(() => new Set(hosts.map((host) => host.hostId)), [hosts]);
  const addable = useMemo(
    () => candidates.filter((candidate) => !rosterHostIds.has(candidate.hostId)),
    [candidates, rosterHostIds],
  );
  return (
    <section data-testid="hosts-roster" className="mt-3">
      <div className="flex items-center justify-between px-2">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">Hosts</h3>
        <AddRosterHostPicker candidates={addable} onAdd={onAdd} />
      </div>
      {error !== null && (
        <div data-testid="hosts-roster-error" className="px-2 py-1 text-xs text-destructive">
          {error}
        </div>
      )}
      {hosts.length === 0 ? (
        <div data-testid="hosts-roster-empty" className="px-2 py-1 text-xs text-muted-foreground">
          No hosts
        </div>
      ) : (
        <ul className="px-1">
          {hosts.map((host) => (
            <HostsRosterRow
              key={host.hostId}
              host={host}
              nowUnixMs={nowUnixMs}
              onRemove={onRemove}
              onStart={onStart}
              onStop={onStop}
              onExtend={onExtend}
              onCancelShutdown={onCancelShutdown}
              renderTaskOutput={renderTaskOutput}
            />
          ))}
        </ul>
      )}
    </section>
  );
}
