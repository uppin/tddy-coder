/**
 * One roster host row (`#host-roster` 10/10): its label, kind, origin ("auto · 2 sessions" /
 * "manual"), state chip, scheduled shutdown with its Extend and Cancel controls, Start / Stop when
 * the host advertises them and its state makes them applicable, its free disk, and Remove — a
 * running start/stop task's output shown inline through `renderTaskOutput`.
 *
 * Test ids: `hosts-roster-row-<hostId>` and its `-state`, `-shutdown`, `-extend-1h`, `-extend-4h`,
 * `-cancel-shutdown`, `-start`, `-stop`, `-disk`, `-remove`, `-task-output`.
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import type React from "react";
import { EXTEND_STEP_MS, type RosterHostRowView } from "./hostsRosterView";

/** A disk reading older than this is worded with its age — the reading a stopped host keeps can be
 * hours old, and the row must not present it as the disk's current free space. */
const DISK_STALE_MS = 30 * 60 * 1000;

const KIND_LABEL: Record<RosterHostRowView["kind"], string> = {
  daemon: "daemon",
  ssh: "ssh",
  coder: "coder",
  vm: "vm",
  unknown: "unknown",
};

const BINARY_UNITS = ["B", "KiB", "MiB", "GiB", "TiB"] as const;

/** A byte count in human-readable binary units: `412 GiB`, `1 TiB`. */
function binaryBytes(bytes: number): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < BINARY_UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const rounded = unit === 0 ? Math.round(value) : Math.round(value * 10) / 10;
  return `${rounded} ${BINARY_UNITS[unit]}`;
}

/** The wall-clock minute an absolute moment lands in, as the operator reads it on their machine. */
function hhmm(atUnixMs: number): string {
  const at = new Date(atUnixMs);
  return `${String(at.getHours()).padStart(2, "0")}:${String(at.getMinutes()).padStart(2, "0")}`;
}

/** How far a scheduled moment still is: `in 2 h`, or in whole minutes below the hour. */
function relativeIn(deltaMs: number): string {
  if (deltaMs >= 60 * 60 * 1000) return `in ${Math.floor(deltaMs / (60 * 60 * 1000))} h`;
  return `in ${Math.max(0, Math.floor(deltaMs / 60_000))} min`;
}

/** How old a measurement is, whole units down: `45 min ago`, `3 h ago`. */
function ago(observedUnixMs: number, nowUnixMs: number): string {
  const minutes = Math.max(0, Math.floor((nowUnixMs - observedUnixMs) / 60_000));
  if (minutes < 60) return `${minutes} min ago`;
  return `${Math.floor(minutes / 60)} h ago`;
}

/** The origin: added by hand, or automatic through the sessions that use it. */
function origin(host: RosterHostRowView): string {
  if (host.manual) return "manual";
  const count = host.viaSessionIds.length;
  return `auto · ${count} session${count === 1 ? "" : "s"}`;
}

/** The state chip's wording: the power state, or `unreachable` with the probe's reason. */
function stateWording(host: RosterHostRowView): string {
  if (!host.reachable) {
    return host.unreachableReason === "" ? "unreachable" : `unreachable — ${host.unreachableReason}`;
  }
  return host.power;
}

/** Start applies to a host that is not up (or not known to be); Stop to one that is running. */
function startApplicable(host: RosterHostRowView): boolean {
  return host.power === "stopped" || host.power === "failed" || host.power === "unknown";
}

function stopApplicable(host: RosterHostRowView): boolean {
  return host.power === "running";
}

export interface HostsRosterRowProps {
  host: RosterHostRowView;
  /** The clock "in 2 h" and the disk reading's age are worded against. */
  nowUnixMs: number;
  onRemove(hostId: string): void;
  onStart(hostId: string): void;
  onStop(hostId: string): void;
  onExtend(hostId: string, byMs: number): void;
  onCancelShutdown(hostId: string): void;
  /** The live output of the row's running start/stop task (the pane passes `TaskLogView`). */
  renderTaskOutput(task: { taskId: string; daemonInstanceId: string }): React.ReactNode;
}

const BUTTON_CLASS =
  "rounded border border-border px-2 py-0.5 text-xs text-muted-foreground hover:bg-muted hover:text-foreground";

export function HostsRosterRow(props: HostsRosterRowProps): React.ReactElement {
  const { host, nowUnixMs, onRemove, onStart, onStop, onExtend, onCancelShutdown, renderTaskOutput } = props;
  const testId = `hosts-roster-row-${host.hostId}`;
  const disk = host.disk;
  const diskStale = disk !== null && nowUnixMs - disk.observedUnixMs > DISK_STALE_MS;
  return (
    <li data-testid={testId} className="rounded px-1 py-1.5 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium text-foreground">{host.label}</span>
        <span
          data-testid={`${testId}-kind`}
          className="rounded bg-muted px-1.5 py-0.5 text-muted-foreground"
        >
          {KIND_LABEL[host.kind]}
        </span>
        <span className="text-muted-foreground">{origin(host)}</span>
        <span
          data-testid={`${testId}-state`}
          className={`rounded px-1.5 py-0.5 ${
            host.reachable ? "bg-muted text-foreground" : "bg-destructive/10 text-destructive"
          }`}
        >
          {stateWording(host)}
        </span>
        {host.shutdownAtUnixMs !== null && (
          <span data-testid={`${testId}-shutdown`} className="text-muted-foreground tabular-nums">
            stops {hhmm(host.shutdownAtUnixMs)} · {relativeIn(host.shutdownAtUnixMs - nowUnixMs)}
            {host.operations.extendShutdown && (
              <>
                <button
                  type="button"
                  data-testid={`${testId}-extend-1h`}
                  className={`${BUTTON_CLASS} ml-2`}
                  onClick={() => onExtend(host.hostId, EXTEND_STEP_MS)}
                >
                  +1 h
                </button>
                <button
                  type="button"
                  data-testid={`${testId}-extend-4h`}
                  className={`${BUTTON_CLASS} ml-1`}
                  onClick={() => onExtend(host.hostId, 4 * EXTEND_STEP_MS)}
                >
                  +4 h
                </button>
              </>
            )}
            {host.operations.cancelShutdown && (
              <button
                type="button"
                data-testid={`${testId}-cancel-shutdown`}
                className={`${BUTTON_CLASS} ml-1`}
                onClick={() => onCancelShutdown(host.hostId)}
              >
                Cancel
              </button>
            )}
          </span>
        )}
        {host.operations.start && startApplicable(host) && (
          <button
            type="button"
            data-testid={`${testId}-start`}
            className={BUTTON_CLASS}
            onClick={() => onStart(host.hostId)}
          >
            Start
          </button>
        )}
        {host.operations.stop && stopApplicable(host) && (
          <button
            type="button"
            data-testid={`${testId}-stop`}
            className={BUTTON_CLASS}
            onClick={() => onStop(host.hostId)}
          >
            Stop
          </button>
        )}
        {disk !== null && (
          <span
            data-testid={`${testId}-disk`}
            data-low={disk.low ? "true" : undefined}
            title={`${binaryBytes(disk.freeBytes)} free of ${binaryBytes(disk.totalBytes)}, measured ${
              ago(disk.observedUnixMs, nowUnixMs)
            }`}
            className={`text-muted-foreground tabular-nums ${
              disk.low ? "text-amber-600 dark:text-amber-400" : ""
            }`}
          >
            {binaryBytes(disk.freeBytes)} free of {binaryBytes(disk.totalBytes)}
            {diskStale ? ` · ${ago(disk.observedUnixMs, nowUnixMs)}` : ""}
          </span>
        )}
        {disk === null && host.diskNeedsNewerDaemon && (
          <span
            data-testid={`${testId}-disk-older-daemon`}
            title="This daemon's build predates the roster's disk probe — update the daemon to see its free disk."
            className="text-muted-foreground"
          >
            older daemon — update it to see disk
          </span>
        )}
        <button
          type="button"
          data-testid={`${testId}-remove`}
          className={`${BUTTON_CLASS} ml-auto`}
          onClick={() => onRemove(host.hostId)}
        >
          Remove
        </button>
      </div>
      {host.runningTask !== null && (
        <div data-testid={`${testId}-task-output`} className="mt-1 rounded border border-border bg-black/5 p-1">
          {renderTaskOutput(host.runningTask)}
        </div>
      )}
    </li>
  );
}
