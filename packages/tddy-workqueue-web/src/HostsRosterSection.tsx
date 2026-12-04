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
import type { AddableHostView, RosterHostRowView } from "./hostsRosterView";

/** One hour, the smaller Extend step. */
export const EXTEND_STEP_MS = 60 * 60 * 1000;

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

export function HostsRosterSection(props: HostsRosterSectionProps) {
  void props;
  // TODO(roster-web): implement
  return <section data-testid="hosts-roster" />;
}
